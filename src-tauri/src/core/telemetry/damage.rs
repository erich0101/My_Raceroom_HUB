//! Real-time vehicle damage localization and aerodynamic/suspension impact diagnostic engine.
//!
//! Uses `$R3E` `car_damage` integrity channels (`1.0` = healthy, `0.0` = destroyed, `-1.0` = N/A)
//! together with a short G-force/load impact ring buffer, high-speed downforce baselines
//! (`current_downforce / v^2`), axle load balance (`tire_load`), and straight-line suspension
//! geometry (`ride_height`, `camber`, `steer_angle_deg`) to localize where damage occurred
//! and quantify its aerodynamic and mechanical effects on track.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::validator::ValidatedFrame;

const IMPACT_RING_CAPACITY: usize = 15;
const MAX_IMPACT_EVENTS: usize = 5;
const DAMAGE_JUMP_THRESHOLD_PCT: f32 = 1.5;
const REPAIR_DROP_THRESHOLD_PCT: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DamageSeverity {
    #[default]
    Optimal,
    Light,
    Moderate,
    Severe,
}

impl DamageSeverity {
    fn from_damage_pct(pct: f32) -> Self {
        if pct >= 30.0 {
            Self::Severe
        } else if pct >= 10.0 {
            Self::Moderate
        } else if pct >= 2.0 {
            Self::Light
        } else {
            Self::Optimal
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Optimal => 0,
            Self::Light => 1,
            Self::Moderate => 2,
            Self::Severe => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AeroDamageZone {
    #[default]
    None,
    FrontAero,
    RearAero,
    BalancedOrDrag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AeroHandlingTendency {
    #[default]
    Neutral,
    HighSpeedUndersteer,
    HighSpeedOversteer,
    StraightDragLoss,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentDamageStatus {
    pub available: bool,
    pub integrity_pct: f32,
    pub damage_pct: f32,
    pub severity: DamageSeverity,
}

impl Default for ComponentDamageStatus {
    fn default() -> Self {
        Self {
            available: false,
            integrity_pct: 100.0,
            damage_pct: 0.0,
            severity: DamageSeverity::Optimal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CornerSuspensionDiagnostic {
    pub damage_score_pct: f32,
    pub severity: DamageSeverity,
    pub has_flatspot: bool,
    pub ride_height_delta_mm: f32,
    pub camber_delta_deg: f32,
    pub badge: String,
}

impl Default for CornerSuspensionDiagnostic {
    fn default() -> Self {
        Self {
            damage_score_pct: 0.0,
            severity: DamageSeverity::Optimal,
            has_flatspot: false,
            ride_height_delta_mm: 0.0,
            camber_delta_deg: 0.0,
            badge: "OK".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AeroControlDiagnostic {
    pub zone: AeroDamageZone,
    pub zone_label: String,
    pub tendency: AeroHandlingTendency,
    pub tendency_label: String,
    pub current_downforce_n: Option<f32>,
    pub front_load_share_pct: Option<f32>,
    pub aero_balance_shift_pct: f32,
    pub downforce_loss_pct: f32,
    pub front_loss_pct: f32,
    pub rear_loss_pct: f32,
    pub est_top_speed_loss_kmh: f32,
    pub est_fast_corner_loss_kmh: f32,
    pub est_high_speed_brake_extend_m: f32,
}

impl Default for AeroControlDiagnostic {
    fn default() -> Self {
        Self {
            zone: AeroDamageZone::None,
            zone_label: "Aero OK".to_string(),
            tendency: AeroHandlingTendency::Neutral,
            tendency_label: "Balance neutral".to_string(),
            current_downforce_n: None,
            front_load_share_pct: None,
            aero_balance_shift_pct: 0.0,
            downforce_loss_pct: 0.0,
            front_loss_pct: 0.0,
            rear_loss_pct: 0.0,
            est_top_speed_loss_kmh: 0.0,
            est_fast_corner_loss_kmh: 0.0,
            est_high_speed_brake_extend_m: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DamageImpactEvent {
    pub lap_number: i32,
    pub lap_distance_m: f32,
    pub direction_label: String,
    pub aero_delta_pct: f32,
    pub suspension_delta_pct: f32,
    pub summary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DamageDiagnosticSnapshot {
    pub overall_severity: DamageSeverity,
    pub total_max_damage_pct: f32,
    pub repair_recommended: bool,
    pub primary_summary: String,
    pub aero: ComponentDamageStatus,
    pub suspension: ComponentDamageStatus,
    pub engine: ComponentDamageStatus,
    pub transmission: ComponentDamageStatus,
    pub aero_control: AeroControlDiagnostic,
    pub corners: [CornerSuspensionDiagnostic; 4],
    pub most_damaged_corner: Option<String>,
    pub steering_pull_deg: f32,
    pub recent_impacts: Vec<DamageImpactEvent>,
}

#[derive(Debug, Clone, Copy)]
struct ImpactSample {
    g_lon: f32,
    g_lat: f32,
    tyre_load_n: [f32; 4],
    tyre_on_mtrl: [i32; 4],
}

#[derive(Debug, Default)]
pub struct DamageDiagnosticTracker {
    ring: VecDeque<ImpactSample>,
    prev_aero_dmg_pct: f32,
    prev_susp_dmg_pct: f32,
    front_aero_weight: f32,
    rear_aero_weight: f32,
    corner_weights: [f32; 4],
    recent_impacts: Vec<DamageImpactEvent>,

    // High-speed aerodynamic baselines & live EMAs
    baseline_df_coeff: Option<f32>,
    live_df_coeff: Option<f32>,
    baseline_front_load_share: Option<f32>,
    live_front_load_share: Option<f32>,
    baseline_vmax_kmh: f32,
    damaged_vmax_kmh: f32,

    // Straight-line suspension geometry & steering alignment
    baseline_steer_deg: Option<f32>,
    live_steer_deg: Option<f32>,
    baseline_front_rh_diff_mm: Option<f32>,
    live_front_rh_diff_mm: Option<f32>,
    baseline_rear_rh_diff_mm: Option<f32>,
    live_rear_rh_diff_mm: Option<f32>,
    baseline_front_camber_diff_deg: Option<f32>,
    live_front_camber_diff_deg: Option<f32>,
    baseline_rear_camber_diff_deg: Option<f32>,
    live_rear_camber_diff_deg: Option<f32>,
}

const CORNER_LABELS: [&str; 4] = ["FL", "FR", "RL", "RR"];

fn component_status(integrity: Option<f32>) -> ComponentDamageStatus {
    match integrity {
        Some(v) => {
            let clamped = v.clamp(0.0, 1.0);
            let integrity_pct = clamped * 100.0;
            let damage_pct = ((1.0 - clamped) * 100.0).max(0.0);
            ComponentDamageStatus {
                available: true,
                integrity_pct,
                damage_pct,
                severity: DamageSeverity::from_damage_pct(damage_pct),
            }
        }
        None => ComponentDamageStatus::default(),
    }
}

fn ema(slot: &mut Option<f32>, sample: f32, alpha: f32) {
    if !sample.is_finite() {
        return;
    }
    *slot = Some(match *slot {
        Some(prev) => prev + (sample - prev) * alpha,
        None => sample,
    });
}

fn compute_front_load_share(tyre_load_n: [f32; 4]) -> Option<f32> {
    if tyre_load_n.iter().any(|&l| !l.is_finite() || l < 0.0) {
        return None;
    }
    let total: f32 = tyre_load_n.iter().sum();
    if total < 500.0 {
        return None;
    }
    Some(((tyre_load_n[0] + tyre_load_n[1]) / total).clamp(0.1, 0.9))
}

impl DamageDiagnosticTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn evaluate(&mut self, frame: &ValidatedFrame) -> DamageDiagnosticSnapshot {
        let aero = component_status(frame.damage_aero_integrity);
        let suspension = component_status(frame.damage_suspension_integrity);
        let engine = component_status(frame.damage_engine_integrity);
        let transmission = component_status(frame.damage_transmission_integrity);

        let aero_dmg = if aero.available { aero.damage_pct } else { 0.0 };
        let susp_dmg = if suspension.available {
            suspension.damage_pct
        } else {
            0.0
        };
        let eng_dmg = if engine.available { engine.damage_pct } else { 0.0 };
        let trans_dmg = if transmission.available {
            transmission.damage_pct
        } else {
            0.0
        };

        // Record short ring buffer before classifying impact spikes
        if self.ring.len() >= IMPACT_RING_CAPACITY {
            self.ring.pop_front();
        }
        self.ring.push_back(ImpactSample {
            g_lon: frame.g_lon,
            g_lat: frame.g_lat,
            tyre_load_n: frame.tyre_load_n,
            tyre_on_mtrl: frame.tyre_on_mtrl,
        });

        let aero_delta = aero_dmg - self.prev_aero_dmg_pct;
        let susp_delta = susp_dmg - self.prev_susp_dmg_pct;

        // Detect new impact damage
        if aero_delta >= DAMAGE_JUMP_THRESHOLD_PCT || susp_delta >= DAMAGE_JUMP_THRESHOLD_PCT {
            let ad = aero_delta.max(0.0);
            let sd = susp_delta.max(0.0);
            self.record_impact_event(frame, ad, sd);
            if ad >= DAMAGE_JUMP_THRESHOLD_PCT {
                self.damaged_vmax_kmh = 0.0;
            }
        } else {
            // Detect pit-stop repairs
            if aero_delta <= -REPAIR_DROP_THRESHOLD_PCT {
                if aero_dmg < 1.5 {
                    self.front_aero_weight = 0.0;
                    self.rear_aero_weight = 0.0;
                    self.damaged_vmax_kmh = 0.0;
                } else if self.prev_aero_dmg_pct > 0.1 {
                    let ratio = (aero_dmg / self.prev_aero_dmg_pct).clamp(0.0, 1.0);
                    self.front_aero_weight *= ratio;
                    self.rear_aero_weight *= ratio;
                }
            }
            if susp_delta <= -REPAIR_DROP_THRESHOLD_PCT {
                if susp_dmg < 1.5 {
                    self.corner_weights = [0.0; 4];
                    self.live_steer_deg = self.baseline_steer_deg;
                } else if self.prev_susp_dmg_pct > 0.1 {
                    let ratio = (susp_dmg / self.prev_susp_dmg_pct).clamp(0.0, 1.0);
                    for w in &mut self.corner_weights {
                        *w *= ratio;
                    }
                }
            }
        }

        self.prev_aero_dmg_pct = aero_dmg;
        self.prev_susp_dmg_pct = susp_dmg;

        // High-speed aerodynamic baseline & live EMA tracking
        let v_ms = frame.speed_kmh / 3.6;
        let is_high_speed_straight = !frame.in_pitlane
            && frame.speed_kmh >= 130.0
            && frame.g_lat.abs() < 0.18
            && frame.g_lon.abs() < 0.30;

        if is_high_speed_straight && v_ms > 20.0 {
            if let Some(df_n) = frame.current_downforce_n {
                let coeff = df_n / (v_ms * v_ms);
                if aero_dmg < 2.0 {
                    ema(&mut self.baseline_df_coeff, coeff, 0.05);
                }
                ema(&mut self.live_df_coeff, coeff, 0.12);
            }

            if let Some(front_share) = compute_front_load_share(frame.tyre_load_n) {
                if aero_dmg < 2.0 {
                    ema(&mut self.baseline_front_load_share, front_share, 0.05);
                }
                ema(&mut self.live_front_load_share, front_share, 0.12);
            }

            if frame.throttle_pct > 95.0 {
                if aero_dmg < 2.0 && eng_dmg < 2.0 {
                    if frame.speed_kmh > self.baseline_vmax_kmh {
                        self.baseline_vmax_kmh = frame.speed_kmh;
                    }
                } else if frame.speed_kmh > self.damaged_vmax_kmh {
                    self.damaged_vmax_kmh = frame.speed_kmh;
                }
            }
        }

        // Straight-line suspension geometry & steering alignment
        let is_clean_straight = !frame.in_pitlane
            && frame.speed_kmh >= 80.0
            && frame.g_lat.abs() < 0.10
            && frame.g_lon.abs() < 0.22;

        if is_clean_straight {
            if susp_dmg < 1.5 {
                ema(&mut self.baseline_steer_deg, frame.steer_angle_deg, 0.04);
                if let (Some(fl), Some(fr)) = (frame.ride_height_mm[0], frame.ride_height_mm[1]) {
                    ema(&mut self.baseline_front_rh_diff_mm, fl - fr, 0.05);
                }
                if let (Some(rl), Some(rr)) = (frame.ride_height_mm[2], frame.ride_height_mm[3]) {
                    ema(&mut self.baseline_rear_rh_diff_mm, rl - rr, 0.05);
                }
                if let (Some(fl), Some(fr)) = (frame.camber_deg[0], frame.camber_deg[1]) {
                    ema(&mut self.baseline_front_camber_diff_deg, fl - fr, 0.05);
                }
                if let (Some(rl), Some(rr)) = (frame.camber_deg[2], frame.camber_deg[3]) {
                    ema(&mut self.baseline_rear_camber_diff_deg, rl - rr, 0.05);
                }
            }

            ema(&mut self.live_steer_deg, frame.steer_angle_deg, 0.10);
            if let (Some(fl), Some(fr)) = (frame.ride_height_mm[0], frame.ride_height_mm[1]) {
                ema(&mut self.live_front_rh_diff_mm, fl - fr, 0.10);
            }
            if let (Some(rl), Some(rr)) = (frame.ride_height_mm[2], frame.ride_height_mm[3]) {
                ema(&mut self.live_rear_rh_diff_mm, rl - rr, 0.10);
            }
            if let (Some(fl), Some(fr)) = (frame.camber_deg[0], frame.camber_deg[1]) {
                ema(&mut self.live_front_camber_diff_deg, fl - fr, 0.10);
            }
            if let (Some(rl), Some(rr)) = (frame.camber_deg[2], frame.camber_deg[3]) {
                ema(&mut self.live_rear_camber_diff_deg, rl - rr, 0.10);
            }
        }

        // Compute aerodynamic loss & balance shift
        let measured_df_loss = match (self.baseline_df_coeff, self.live_df_coeff) {
            (Some(base), Some(live)) if base > 0.05 => ((1.0 - live / base) * 100.0).clamp(0.0, 100.0),
            _ => 0.0,
        };
        let analytical_df_loss = (aero_dmg * 0.85).clamp(0.0, 100.0);
        let downforce_loss_pct = if aero_dmg < 1.0 {
            0.0
        } else if self.baseline_df_coeff.is_some() && self.live_df_coeff.is_some() && measured_df_loss > 0.5 {
            (measured_df_loss * 0.65 + analytical_df_loss * 0.35).clamp(0.0, 100.0)
        } else {
            analytical_df_loss
        };

        let aero_balance_shift_pct = match (self.baseline_front_load_share, self.live_front_load_share) {
            (Some(base), Some(live)) if aero_dmg >= 1.0 => (live - base) * 100.0,
            _ if aero_dmg >= 1.0 => {
                let total_w = self.front_aero_weight + self.rear_aero_weight;
                if total_w > 0.1 {
                    ((self.rear_aero_weight - self.front_aero_weight) / total_w)
                        * (aero_dmg * 0.18).min(8.0)
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };

        let (zone, zone_label, tendency, tendency_label, front_loss_pct, rear_loss_pct) =
            if aero_dmg < 2.0 {
                (
                    AeroDamageZone::None,
                    "Aero OK".to_string(),
                    AeroHandlingTendency::Neutral,
                    "Balance neutral".to_string(),
                    0.0,
                    0.0,
                )
            } else if aero_balance_shift_pct <= -1.0
                || self.front_aero_weight > self.rear_aero_weight * 1.25 + 1.0
            {
                let f_loss = (downforce_loss_pct * 1.35).clamp(0.0, 100.0);
                let r_loss = (downforce_loss_pct * 0.35).clamp(0.0, 100.0);
                (
                    AeroDamageZone::FrontAero,
                    "Alerón / Splitter Del.".to_string(),
                    AeroHandlingTendency::HighSpeedUndersteer,
                    "Subviraje en alta vel.".to_string(),
                    f_loss,
                    r_loss,
                )
            } else if aero_balance_shift_pct >= 1.0
                || self.rear_aero_weight > self.front_aero_weight * 1.25 + 1.0
            {
                let r_loss = (downforce_loss_pct * 1.35).clamp(0.0, 100.0);
                let f_loss = (downforce_loss_pct * 0.35).clamp(0.0, 100.0);
                (
                    AeroDamageZone::RearAero,
                    "Alerón / Difusor Tras.".to_string(),
                    AeroHandlingTendency::HighSpeedOversteer,
                    "Sobreviraje en alta vel.".to_string(),
                    f_loss,
                    r_loss,
                )
            } else {
                (
                    AeroDamageZone::BalancedOrDrag,
                    "Carrocería / Drag general".to_string(),
                    AeroHandlingTendency::StraightDragLoss,
                    "Pérdida de punta / carga".to_string(),
                    downforce_loss_pct,
                    downforce_loss_pct,
                )
            };

        let analytical_vmax_loss = aero_dmg * 0.26 + eng_dmg * 0.18;
        let est_top_speed_loss_kmh = if aero_dmg < 1.5 && eng_dmg < 1.5 {
            0.0
        } else if self.baseline_vmax_kmh > 140.0
            && self.damaged_vmax_kmh > self.baseline_vmax_kmh * 0.85
        {
            let measured = (self.baseline_vmax_kmh - self.damaged_vmax_kmh).max(0.0);
            measured * 0.55 + analytical_vmax_loss * 0.45
        } else {
            analytical_vmax_loss
        };
        let est_fast_corner_loss_kmh = downforce_loss_pct * 0.32;
        let est_high_speed_brake_extend_m = downforce_loss_pct * 0.45;

        let aero_control = AeroControlDiagnostic {
            zone,
            zone_label,
            tendency,
            tendency_label,
            current_downforce_n: frame.current_downforce_n,
            front_load_share_pct: self.live_front_load_share.map(|s| s * 100.0),
            aero_balance_shift_pct,
            downforce_loss_pct,
            front_loss_pct,
            rear_loss_pct,
            est_top_speed_loss_kmh,
            est_fast_corner_loss_kmh,
            est_high_speed_brake_extend_m,
        };

        // Suspension corners & steering pull
        let steering_pull_deg = match (self.baseline_steer_deg, self.live_steer_deg) {
            (Some(base), Some(live)) if susp_dmg >= 1.5 => live - base,
            _ => 0.0,
        };

        let front_rh_dev = match (self.baseline_front_rh_diff_mm, self.live_front_rh_diff_mm) {
            (Some(b), Some(l)) => l - b,
            _ => 0.0,
        };
        let rear_rh_dev = match (self.baseline_rear_rh_diff_mm, self.live_rear_rh_diff_mm) {
            (Some(b), Some(l)) => l - b,
            _ => 0.0,
        };
        let front_cb_dev = match (
            self.baseline_front_camber_diff_deg,
            self.live_front_camber_diff_deg,
        ) {
            (Some(b), Some(l)) => l - b,
            _ => 0.0,
        };
        let rear_cb_dev = match (
            self.baseline_rear_camber_diff_deg,
            self.live_rear_camber_diff_deg,
        ) {
            (Some(b), Some(l)) => l - b,
            _ => 0.0,
        };

        let total_corner_w: f32 = self.corner_weights.iter().sum();
        let mut corners: [CornerSuspensionDiagnostic; 4] = Default::default();
        let mut max_corner_score = 0.0f32;
        let mut max_corner_idx: Option<usize> = None;

        for i in 0..4 {
            let has_flatspot = frame.tyre_flatspot[i] != 0;
            let rh_delta = match i {
                0 => front_rh_dev * 0.5,
                1 => -front_rh_dev * 0.5,
                2 => rear_rh_dev * 0.5,
                _ => -rear_rh_dev * 0.5,
            };
            let cb_delta = match i {
                0 => front_cb_dev * 0.5,
                1 => -front_cb_dev * 0.5,
                2 => rear_cb_dev * 0.5,
                _ => -rear_cb_dev * 0.5,
            };

            let weight_share = if total_corner_w > 0.1 {
                self.corner_weights[i] / total_corner_w
            } else {
                0.25
            };
            let geom_penalty = (rh_delta.abs() * 1.2 + cb_delta.abs() * 8.0).min(18.0);
            let base_score = if susp_dmg >= 1.5 {
                (susp_dmg * (0.35 + weight_share * 1.45) + geom_penalty).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let score = if has_flatspot {
                base_score.max(12.0)
            } else {
                base_score
            };
            let severity = DamageSeverity::from_damage_pct(score);
            let badge = if has_flatspot && susp_dmg < 1.5 {
                "PLANO".to_string()
            } else if has_flatspot {
                "SUSP+PL".to_string()
            } else if score >= 30.0 {
                "DAÑADA".to_string()
            } else if score >= 10.0 {
                "TOQUE".to_string()
            } else if score >= 2.0 {
                "LEVE".to_string()
            } else {
                "OK".to_string()
            };

            if score >= 2.0 && score > max_corner_score {
                max_corner_score = score;
                max_corner_idx = Some(i);
            }

            corners[i] = CornerSuspensionDiagnostic {
                damage_score_pct: score,
                severity,
                has_flatspot,
                ride_height_delta_mm: rh_delta,
                camber_delta_deg: cb_delta,
                badge,
            };
        }

        let most_damaged_corner = max_corner_idx.map(|i| CORNER_LABELS[i].to_string());

        let total_max_damage_pct = aero_dmg.max(susp_dmg).max(eng_dmg).max(trans_dmg);
        let overall_severity = [
            aero.severity,
            suspension.severity,
            engine.severity,
            transmission.severity,
        ]
        .into_iter()
        .max_by_key(|s| s.rank())
        .unwrap_or(DamageSeverity::Optimal);

        let repair_recommended = total_max_damage_pct >= 18.0
            || aero_dmg >= 15.0
            || susp_dmg >= 15.0
            || eng_dmg >= 18.0
            || trans_dmg >= 20.0;

        let primary_summary = if total_max_damage_pct < 2.0 {
            "Vehículo íntegro — sin daños relevantes".to_string()
        } else {
            let mut parts: Vec<String> = Vec::new();
            if aero_dmg >= 2.0 {
                parts.push(format!("{} -{:.0}%", aero_control.zone_label, aero_dmg));
            }
            if susp_dmg >= 2.0 {
                if let Some(ref c) = most_damaged_corner {
                    parts.push(format!("Susp. {c} -{:.0}%", susp_dmg));
                } else {
                    parts.push(format!("Susp. -{:.0}%", susp_dmg));
                }
            }
            if eng_dmg >= 2.0 {
                parts.push(format!("Motor -{:.0}%", eng_dmg));
            }
            if trans_dmg >= 2.0 {
                parts.push(format!("Caja -{:.0}%", trans_dmg));
            }
            parts.join(" · ")
        };

        DamageDiagnosticSnapshot {
            overall_severity,
            total_max_damage_pct,
            repair_recommended,
            primary_summary,
            aero,
            suspension,
            engine,
            transmission,
            aero_control,
            corners,
            most_damaged_corner,
            steering_pull_deg,
            recent_impacts: self.recent_impacts.clone(),
        }
    }

    fn record_impact_event(
        &mut self,
        frame: &ValidatedFrame,
        aero_delta_pct: f32,
        susp_delta_pct: f32,
    ) {
        let mut peak_g_lon = frame.g_lon;
        let mut peak_g_lat = frame.g_lat;
        let mut peak_loads = frame.tyre_load_n;
        let mut off_track_hits = [0u32; 4];

        for s in &self.ring {
            if s.g_lon.abs() > peak_g_lon.abs() {
                peak_g_lon = s.g_lon;
            }
            if s.g_lat.abs() > peak_g_lat.abs() {
                peak_g_lat = s.g_lat;
            }
            for i in 0..4 {
                if s.tyre_load_n[i] > peak_loads[i] {
                    peak_loads[i] = s.tyre_load_n[i];
                }
                if s.tyre_on_mtrl[i] != 1 {
                    off_track_hits[i] += 1;
                }
            }
        }

        let magnitude = (aero_delta_pct + susp_delta_pct).max(1.0);
        let is_front = peak_g_lon <= -0.45;
        let is_rear = peak_g_lon >= 0.40;
        let left_bias = (off_track_hits[0] + off_track_hits[2]) as f32
            + (peak_loads[0] + peak_loads[2] - peak_loads[1] - peak_loads[3]).max(0.0) / 1500.0
            + if peak_g_lat > 0.35 { 1.5 } else { 0.0 };
        let right_bias = (off_track_hits[1] + off_track_hits[3]) as f32
            + (peak_loads[1] + peak_loads[3] - peak_loads[0] - peak_loads[2]).max(0.0) / 1500.0
            + if peak_g_lat < -0.35 { 1.5 } else { 0.0 };

        let is_left = left_bias > right_bias + 0.6;
        let is_right = right_bias > left_bias + 0.6;

        let direction_label = if is_front && is_left {
            "Frontal-Izq"
        } else if is_front && is_right {
            "Frontal-Der"
        } else if is_front {
            "Frontal"
        } else if is_rear && is_left {
            "Trasero-Izq"
        } else if is_rear && is_right {
            "Trasero-Der"
        } else if is_rear {
            "Trasero"
        } else if is_left {
            "Lateral-Izq"
        } else if is_right {
            "Lateral-Der"
        } else {
            "Contacto"
        };

        // Distribute aerodynamic impact weight
        if aero_delta_pct >= DAMAGE_JUMP_THRESHOLD_PCT {
            if is_front {
                self.front_aero_weight += aero_delta_pct;
            } else if is_rear {
                self.rear_aero_weight += aero_delta_pct;
            } else {
                self.front_aero_weight += aero_delta_pct * 0.5;
                self.rear_aero_weight += aero_delta_pct * 0.5;
            }
        }

        // Distribute suspension corner weights [FL, FR, RL, RR]
        let mut w = [0.25f32; 4];
        if is_front {
            w = [0.40, 0.40, 0.10, 0.10];
        } else if is_rear {
            w = [0.10, 0.10, 0.40, 0.40];
        }
        if is_left {
            w[0] *= 1.9;
            w[2] *= 1.5;
            w[1] *= 0.5;
            w[3] *= 0.6;
        } else if is_right {
            w[1] *= 1.9;
            w[3] *= 1.5;
            w[0] *= 0.5;
            w[2] *= 0.6;
        }
        let sum_w: f32 = w.iter().sum();
        for i in 0..4 {
            self.corner_weights[i] += (w[i] / sum_w) * magnitude;
        }

        let summary = format!(
            "V{} · {:.0}m · {} (Aero +{:.0}% / Susp +{:.0}%)",
            frame.completed_laps + 1,
            frame.lap_distance_m,
            direction_label,
            aero_delta_pct,
            susp_delta_pct
        );
        self.recent_impacts.insert(
            0,
            DamageImpactEvent {
                lap_number: frame.completed_laps + 1,
                lap_distance_m: frame.lap_distance_m,
                direction_label: direction_label.to_string(),
                aero_delta_pct,
                suspension_delta_pct: susp_delta_pct,
                summary,
            },
        );
        self.recent_impacts.truncate(MAX_IMPACT_EVENTS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::telemetry::r3e_binding::{R3eShared, R3E_VERSION_MAJOR};
    use crate::core::telemetry::validator::validate_raw_frame;

    fn make_frame(
        speed_ms: f32,
        g_lon: f32,
        g_lat: f32,
        aero_int: f32,
        susp_int: f32,
        downforce_n: f32,
        tyre_loads: [f32; 4],
    ) -> ValidatedFrame {
        let mut raw = R3eShared::zeroed();
        raw.version_major = R3E_VERSION_MAJOR;
        raw.version_minor = 6;
        raw.track_id = 1675;
        raw.layout_id = 2510;
        raw.layout_length = 3629.0;
        raw.completed_laps = 1;
        raw.lap_distance = 620.0;
        raw.car_speed = speed_ms;
        raw.throttle_raw = 1.0;
        raw.local_acceleration.x = g_lat * 9.80665;
        raw.local_acceleration.z = -g_lon * 9.80665;
        raw.car_damage.engine = 1.0;
        raw.car_damage.transmission = 1.0;
        raw.car_damage.aerodynamics = aero_int;
        raw.car_damage.suspension = susp_int;
        raw.player.current_downforce = downforce_n as f64;
        raw.player.ride_height = [0.055, 0.055, 0.065, 0.065];
        raw.player.camber = [-0.05, -0.05, -0.04, -0.04];
        for i in 0..4 {
            raw.tire_load[i] = tyre_loads[i];
            raw.tire_on_mtrl[i] = 1;
        }
        validate_raw_frame(&raw).unwrap()
    }

    #[test]
    fn healthy_car_reports_optimal_and_learns_aero_baseline() {
        let mut tracker = DamageDiagnosticTracker::new();
        let healthy = make_frame(
            60.0, // 216 km/h
            0.05,
            0.02,
            1.0,
            1.0,
            3600.0,
            [3500.0, 3500.0, 4000.0, 4000.0],
        );
        let snap = tracker.evaluate(&healthy);
        assert_eq!(snap.overall_severity, DamageSeverity::Optimal);
        assert_eq!(snap.aero_control.zone, AeroDamageZone::None);
        assert_eq!(snap.aero_control.tendency, AeroHandlingTendency::Neutral);
        assert_eq!(snap.aero_control.downforce_loss_pct, 0.0);
        assert!(!snap.repair_recommended);
        assert_eq!(snap.most_damaged_corner, None);
    }

    #[test]
    fn frontal_left_impact_diagnoses_front_aero_understeer_and_fl_corner() {
        let mut tracker = DamageDiagnosticTracker::new();
        // Establish healthy high-speed baseline
        let base = make_frame(
            60.0,
            0.05,
            0.0,
            1.0,
            1.0,
            3600.0,
            [3500.0, 3500.0, 4000.0, 4000.0],
        );
        for _ in 0..5 {
            tracker.evaluate(&base);
        }

        // Frontal-left impact frame with kerb hit and heavy FL load spike
        let mut impact = make_frame(
            52.0,
            -2.4,
            0.9,
            0.80,
            0.88,
            2100.0,
            [7200.0, 2800.0, 2900.0, 2600.0],
        );
        impact.tyre_on_mtrl[0] = 2; // kerb/off-track hit on FL
        let snap_impact = tracker.evaluate(&impact);
        assert_eq!(snap_impact.recent_impacts.len(), 1);
        assert_eq!(snap_impact.recent_impacts[0].direction_label, "Frontal-Izq");
        assert_eq!(snap_impact.aero_control.zone, AeroDamageZone::FrontAero);
        assert_eq!(
            snap_impact.aero_control.tendency,
            AeroHandlingTendency::HighSpeedUndersteer
        );
        assert_eq!(snap_impact.most_damaged_corner.as_deref(), Some("FL"));
        assert!(snap_impact.aero_control.downforce_loss_pct > 10.0);
        assert!(snap_impact.aero_control.est_top_speed_loss_kmh > 3.0);
        assert!(snap_impact.aero_control.est_high_speed_brake_extend_m > 4.0);
        assert!(snap_impact.repair_recommended);
    }

    #[test]
    fn rear_impact_and_pit_repair_cycle() {
        let mut tracker = DamageDiagnosticTracker::new();
        let base = make_frame(
            60.0,
            0.05,
            0.0,
            1.0,
            1.0,
            3600.0,
            [3500.0, 3500.0, 4000.0, 4000.0],
        );
        for _ in 0..4 {
            tracker.evaluate(&base);
        }

        // Rear hit pushing car forward (positive G-lon)
        let rear_hit = make_frame(
            58.0,
            1.8,
            0.0,
            0.78,
            0.90,
            2600.0,
            [3600.0, 3600.0, 3100.0, 3100.0],
        );
        let snap = tracker.evaluate(&rear_hit);
        assert_eq!(snap.aero_control.zone, AeroDamageZone::RearAero);
        assert_eq!(
            snap.aero_control.tendency,
            AeroHandlingTendency::HighSpeedOversteer
        );

        // Pit repair restores 100% integrity
        let repaired = make_frame(
            60.0,
            0.0,
            0.0,
            1.0,
            1.0,
            3600.0,
            [3500.0, 3500.0, 4000.0, 4000.0],
        );
        let snap_repaired = tracker.evaluate(&repaired);
        assert_eq!(snap_repaired.overall_severity, DamageSeverity::Optimal);
        assert_eq!(snap_repaired.aero_control.zone, AeroDamageZone::None);
        assert!(!snap_repaired.repair_recommended);
    }
}
