//! Dynamic kinematic braking-point and per-wheel grip root-cause diagnostic engine
//! (Hot Path, zero SQLite).
//!
//! Computes front-biased effective braking grip from `$R3E` (`tire_grip`, `tire_dirt`,
//! `tire_flatspot`, `tire_on_mtrl`, `tire_speed`, `tire_pressure`, and 3-zone `tire_temp`),
//! classifies why each individual wheel loses grip (speed/slip, dirty track/surface, or
//! tire pressure), and adjusts each learned corner's braking distance dynamically:
//!
//!   d_req = (v^2 - v_apex^2) / (2 * a_ref * (mu_eff / mu_ref)) + v * t_reaction

use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::core::exporter::segmentation::{detect_track_segments, evaluate_segment_metrics};
use crate::core::hud::config::{DEFAULT_PRESSURE_MAX_KPA, DEFAULT_PRESSURE_MIN_KPA};

use super::normalizer::NormalizedLapSample;

const WHEEL_LABELS: [&str; 4] = ["FL", "FR", "RL", "RR"];

/// Thread-safe RAM store for configurable hot tire pressure window (in kPa).
#[derive(Clone)]
pub struct GripConfigStore {
    inner: Arc<RwLock<(f32, f32)>>,
}

impl Default for GripConfigStore {
    fn default() -> Self {
        Self {
            inner: Arc::new(RwLock::new((
                DEFAULT_PRESSURE_MIN_KPA,
                DEFAULT_PRESSURE_MAX_KPA,
            ))),
        }
    }
}

impl GripConfigStore {
    pub fn new(min_kpa: f32, max_kpa: f32) -> Self {
        let store = Self::default();
        store.set_pressure_window_kpa(min_kpa, max_kpa);
        store
    }

    pub fn get_pressure_window_kpa(&self) -> (f32, f32) {
        self.inner
            .read()
            .map(|g| *g)
            .unwrap_or((DEFAULT_PRESSURE_MIN_KPA, DEFAULT_PRESSURE_MAX_KPA))
    }

    pub fn set_pressure_window_kpa(&self, min_kpa: f32, max_kpa: f32) {
        let lo = min_kpa.clamp(100.0, 260.0);
        let hi = max_kpa.clamp(lo + 4.0, 280.0);
        if let Ok(mut g) = self.inner.write() {
            *g = (lo, hi);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BrakeAlertLevel {
    #[default]
    Idle,
    Prepare,
    BrakeNow,
    OverspeedCritical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GripLossCause {
    #[default]
    Optimal,
    OffTrack,
    Kerb,
    DirtyTread,
    WheelLock,
    WheelSpin,
    CornerOverspeed,
    LowPressure,
    HighPressure,
    ThermalOrWear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PressureState {
    #[default]
    Optimal,
    Low,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelGripDiagnostic {
    pub grip_pct: f32,
    pub cause: GripLossCause,
    pub badge: String,
    pub pressure_state: PressureState,
    pub slip_ratio: f32,
    pub dirt_pct: f32,
}

impl Default for WheelGripDiagnostic {
    fn default() -> Self {
        Self {
            grip_pct: 100.0,
            cause: GripLossCause::Optimal,
            badge: "OK".to_string(),
            pressure_state: PressureState::Optimal,
            slip_ratio: 0.0,
            dirt_pct: 0.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrakingAlertSnapshot {
    pub level: BrakeAlertLevel,
    pub effective_grip_pct: f32,
    pub wheel_grip_pct: [f32; 4],
    pub wheels: [WheelGripDiagnostic; 4],
    pub primary_cause_label: Option<String>,
    pub off_track_wheels: u8,
    pub zones_learned: usize,
    pub corner_label: Option<String>,
    pub dist_to_brake_m: Option<f32>,
    pub early_shift_m: f32,
    pub speed_delta_kmh: f32,
    pub target_apex_kmh: Option<f32>,
    pub urgency_norm: f32,
}

#[derive(Debug, Clone)]
pub struct BrakingZoneTarget {
    pub corner_id: String,
    pub brake_start_dist_m: f32,
    pub apex_dist_m: f32,
    pub entry_speed_ms: f32,
    pub apex_speed_ms: f32,
    pub ref_decel_ms2: f32,
    pub ref_grip: f32,
}

pub struct WheelTelemetryInputs {
    pub speed_kmh: f32,
    pub throttle_pct: f32,
    pub brake_pct: f32,
    pub g_lat: f32,
    pub g_lon: f32,
    pub raw_grip: [f32; 4],
    pub dirt: [f32; 4],
    pub flatspot: [i32; 4],
    pub mtrl: [i32; 4],
    pub temp_zones_c: [[f32; 3]; 4],
    pub temp_avg_c: [f32; 4],
    pub pressure_kpa: [f32; 4],
    pub wear_pct: [f32; 4],
    pub tyre_speed_ms: [f32; 4],
    pub pressure_min_kpa: f32,
    pub pressure_max_kpa: f32,
}

fn cause_severity(cause: GripLossCause, grip_pct: f32, wheel_idx: usize) -> f32 {
    let base = match cause {
        GripLossCause::OffTrack => 100.0,
        GripLossCause::WheelLock => 92.0,
        GripLossCause::WheelSpin => 86.0,
        GripLossCause::DirtyTread => 78.0,
        GripLossCause::CornerOverspeed => 74.0,
        GripLossCause::HighPressure | GripLossCause::LowPressure => 66.0,
        GripLossCause::Kerb => 58.0,
        GripLossCause::ThermalOrWear => 52.0,
        GripLossCause::Optimal => 0.0,
    };
    if base == 0.0 {
        return 0.0;
    }
    let front_bonus = if wheel_idx < 2 { 6.0 } else { 0.0 };
    base + front_bonus + (100.0 - grip_pct) * 0.3
}

/// Computes per-wheel grip (`0.15..=1.0`), root-cause classification, pressure state,
/// front-biased effective braking grip (65% front / 35% rear), and off-track count.
pub fn diagnose_wheels(input: &WheelTelemetryInputs) -> ([WheelGripDiagnostic; 4], f32, u8) {
    let car_speed_ms = (input.speed_kmh / 3.6).max(0.0);
    let mut wheel_grip = [1.0f32; 4];
    let mut off_track_wheels: u8 = 0;
    let mut diags: [WheelGripDiagnostic; 4] = Default::default();

    for i in 0..4 {
        let base = if input.raw_grip[i].is_finite() && input.raw_grip[i] >= 0.0 {
            input.raw_grip[i].clamp(0.15, 1.0)
        } else {
            let t = input.temp_avg_c[i];
            let temp_factor = if t < 75.0 {
                let frac = ((75.0 - t) / 30.0).clamp(0.0, 1.0);
                1.0 - 0.16 * frac
            } else if t > 98.0 {
                let frac = ((t - 98.0) / 22.0).clamp(0.0, 1.0);
                1.0 - 0.18 * frac
            } else {
                1.0
            };
            let wear_factor = 0.75 + 0.25 * (input.wear_pct[i] / 100.0).clamp(0.0, 1.0);
            (temp_factor * wear_factor).clamp(0.15, 1.0)
        };

        // Surface modifier
        let mut g = match input.mtrl[i] {
            2 => {
                off_track_wheels = off_track_wheels.saturating_add(1);
                base.min(0.58)
            }
            3 | 4 => {
                off_track_wheels = off_track_wheels.saturating_add(1);
                base.min(0.48)
            }
            5 => base * 0.93,
            _ => base,
        };

        // Pressure state: hot pressure window + 3-zone thermal crown signature
        let p = input.pressure_kpa[i];
        let zones = input.temp_zones_c[i];
        let center_t = zones[1];
        let edges_avg = 0.5 * (zones[0] + zones[2]);
        let edges_max = zones[0].max(zones[2]);
        let pressure_state = if p > 50.0 {
            if p < input.pressure_min_kpa
                || (p < input.pressure_min_kpa + 6.0 && center_t < edges_avg - 4.5)
            {
                let deficit = (input.pressure_min_kpa - p).max(2.0);
                let penalty = (deficit / 30.0).clamp(0.02, 0.10);
                g *= 1.0 - penalty;
                PressureState::Low
            } else if p > input.pressure_max_kpa
                || (p > input.pressure_max_kpa - 6.0 && center_t > edges_max + 5.5)
            {
                let excess = (p - input.pressure_max_kpa).max(2.0);
                let penalty = (excess / 30.0).clamp(0.02, 0.10);
                g *= 1.0 - penalty;
                PressureState::High
            } else {
                PressureState::Optimal
            }
        } else {
            PressureState::Optimal
        };

        // Dirt & flatspot
        let dirt = input.dirt[i].clamp(0.0, 1.0);
        if dirt > 0.01 {
            g *= 1.0 - 0.18 * dirt;
        }
        if input.flatspot[i] == 1 {
            g *= 0.95;
        }

        // Longitudinal slip detection (lockup / wheelspin)
        let ws = input.tyre_speed_ms[i];
        let mut slip_ratio = 0.0f32;
        let mut is_lock = false;
        let mut is_spin = false;
        if ws.is_finite() && ws >= 0.0 && car_speed_ms > 3.0 {
            slip_ratio = (ws - car_speed_ms) / car_speed_ms;
            if car_speed_ms > 6.0 && input.brake_pct >= 12.0 && slip_ratio < -0.12 {
                is_lock = true;
                g *= 0.86; // sliding friction loss during active lockup
            } else if input.throttle_pct >= 25.0 && slip_ratio > 0.12 && (ws - car_speed_ms) > 1.8 {
                is_spin = true;
                g *= 0.90;
            }
        }

        let grip_norm = g.clamp(0.15, 1.0);
        let grip_pct = grip_norm * 100.0;
        wheel_grip[i] = grip_norm;

        // Classify dominant grip-loss root cause
        let combined_g = input.g_lat.hypot(input.g_lon);
        let (cause, badge) = if input.mtrl[i] == 2 {
            (GripLossCause::OffTrack, "PASTO")
        } else if input.mtrl[i] == 3 || input.mtrl[i] == 4 {
            (GripLossCause::OffTrack, "GRAVA")
        } else if is_lock {
            (GripLossCause::WheelLock, "LOCK")
        } else if is_spin {
            (GripLossCause::WheelSpin, "SPIN")
        } else if dirt >= 0.06 {
            (GripLossCause::DirtyTread, "SUCIO")
        } else if input.mtrl[i] == 5 {
            (GripLossCause::Kerb, "PIANO")
        } else if pressure_state == PressureState::Low {
            (GripLossCause::LowPressure, "PSI ↓")
        } else if pressure_state == PressureState::High {
            (GripLossCause::HighPressure, "PSI ↑")
        } else if (input.g_lat.abs() >= 0.75 || combined_g >= 1.05) && grip_pct < 89.0 {
            (GripLossCause::CornerOverspeed, "VEL/SLIP")
        } else if input.flatspot[i] == 1 {
            (GripLossCause::ThermalOrWear, "PLANO")
        } else if input.temp_avg_c[i] > 0.0 && input.temp_avg_c[i] < 70.0 {
            (GripLossCause::ThermalOrWear, "FRÍO")
        } else if input.temp_avg_c[i] > 105.0 {
            (GripLossCause::ThermalOrWear, "CALOR")
        } else if input.wear_pct[i] < 45.0 {
            (GripLossCause::ThermalOrWear, "DESG.")
        } else {
            (GripLossCause::Optimal, "OK")
        };

        diags[i] = WheelGripDiagnostic {
            grip_pct,
            cause,
            badge: badge.to_string(),
            pressure_state,
            slip_ratio,
            dirt_pct: dirt * 100.0,
        };
    }

    let eff = (0.325 * (wheel_grip[0] + wheel_grip[1]) + 0.175 * (wheel_grip[2] + wheel_grip[3]))
        .clamp(0.15, 1.0);
    (diags, eff, off_track_wheels)
}

/// Legacy compatibility helper computing per-wheel normalized grip values, effective grip, and off-track count.
pub fn compute_effective_grip(
    raw_grip: [f32; 4],
    dirt: [f32; 4],
    flatspot: [i32; 4],
    mtrl: [i32; 4],
    temp_avg_c: [f32; 4],
    wear_pct: [f32; 4],
) -> ([f32; 4], f32, u8) {
    let input = WheelTelemetryInputs {
        speed_kmh: 120.0,
        throttle_pct: 0.0,
        brake_pct: 0.0,
        g_lat: 0.0,
        g_lon: 0.0,
        raw_grip,
        dirt,
        flatspot,
        mtrl,
        temp_zones_c: [
            [temp_avg_c[0]; 3],
            [temp_avg_c[1]; 3],
            [temp_avg_c[2]; 3],
            [temp_avg_c[3]; 3],
        ],
        temp_avg_c,
        pressure_kpa: [185.0; 4],
        wear_pct,
        tyre_speed_ms: [-1.0; 4],
        pressure_min_kpa: DEFAULT_PRESSURE_MIN_KPA,
        pressure_max_kpa: DEFAULT_PRESSURE_MAX_KPA,
    };
    let (diags, eff, off) = diagnose_wheels(&input);
    (
        [
            diags[0].grip_pct / 100.0,
            diags[1].grip_pct / 100.0,
            diags[2].grip_pct / 100.0,
            diags[3].grip_pct / 100.0,
        ],
        eff,
        off,
    )
}

fn select_primary_cause(
    wheels: &[WheelGripDiagnostic; 4],
    early_shift_m: f32,
    speed_delta_kmh: f32,
) -> Option<String> {
    let worst = (0..4)
        .filter(|&i| wheels[i].cause != GripLossCause::Optimal)
        .max_by(|&a, &b| {
            let sa = cause_severity(wheels[a].cause, wheels[a].grip_pct, a);
            let sb = cause_severity(wheels[b].cause, wheels[b].grip_pct, b);
            sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
        });

    if let Some(idx) = worst {
        return Some(format!("{} {}", WHEEL_LABELS[idx], wheels[idx].badge));
    }

    if early_shift_m >= 3.0 && speed_delta_kmh >= 3.5 {
        return Some("EXCESO VEL".to_string());
    }

    None
}

/// Extracts braking zone targets from a 5m-normalized clean lap using the shared
/// geometric segmentation engine.
pub fn extract_zones_from_samples(
    samples: &[NormalizedLapSample],
    track_length_m: f32,
) -> Vec<BrakingZoneTarget> {
    if samples.len() < 12 || !track_length_m.is_finite() || track_length_m <= 50.0 {
        return Vec::new();
    }

    let defs = detect_track_segments(samples, track_length_m);
    let metrics = evaluate_segment_metrics(samples, &defs);
    let mut zones = Vec::new();

    for m in metrics {
        if !m.is_corner || (m.entry_speed_kmh - m.min_speed_kmh) < 15.0 {
            continue;
        }

        let slice: Vec<&NormalizedLapSample> = samples
            .iter()
            .filter(|s| s.dist_m >= m.start_dist_m && s.dist_m <= m.end_dist_m)
            .collect();
        if slice.is_empty() {
            continue;
        }

        let apex_sample = slice
            .iter()
            .min_by(|a, b| {
                a.speed_kmh
                    .partial_cmp(&b.speed_kmh)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
            .unwrap();

        let brake_start_dist_m = m.brake_start_dist_m.unwrap_or(m.start_dist_m);
        let entry_speed_kmh = slice
            .iter()
            .filter(|s| s.dist_m <= apex_sample.dist_m)
            .map(|s| s.speed_kmh)
            .fold(m.entry_speed_kmh, f32::max);

        let v_entry = (entry_speed_kmh / 3.6).max(5.0);
        let v_apex = (apex_sample.speed_kmh / 3.6).max(3.0);
        if v_entry <= v_apex + 3.0 {
            continue;
        }

        let span_m = (apex_sample.dist_m - brake_start_dist_m).max(15.0);
        let ref_decel_ms2 = ((v_entry * v_entry - v_apex * v_apex) / (2.0 * span_m)).clamp(6.5, 22.0);
        let short_label = m
            .segment_id
            .split('_')
            .next()
            .unwrap_or(&m.segment_id)
            .to_string();

        zones.push(BrakingZoneTarget {
            corner_id: short_label,
            brake_start_dist_m,
            apex_dist_m: apex_sample.dist_m,
            entry_speed_ms: v_entry,
            apex_speed_ms: v_apex,
            ref_decel_ms2,
            ref_grip: 0.96,
        });
    }

    zones
}

fn forward_track_dist(from_m: f32, to_m: f32, track_len: f32) -> f32 {
    if !from_m.is_finite() || !to_m.is_finite() || !track_len.is_finite() || track_len <= 0.0 {
        return 0.0;
    }
    let wrapped = (to_m - from_m).rem_euclid(track_len);
    if wrapped.is_finite() {
        wrapped
    } else {
        0.0
    }
}

#[derive(Debug, Default)]
pub struct BrakingTracker {
    zones: Vec<BrakingZoneTarget>,
    best_lap_time_sec: Option<f32>,
}

impl BrakingTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.zones.clear();
        self.best_lap_time_sec = None;
    }

    pub fn zones_len(&self) -> usize {
        self.zones.len()
    }

    pub fn set_zones(&mut self, zones: Vec<BrakingZoneTarget>) {
        self.zones = zones;
    }

    pub fn update_zones_from_samples(
        &mut self,
        samples: &[NormalizedLapSample],
        track_length_m: f32,
        lap_time_sec: Option<f32>,
    ) {
        let should_update = match (self.best_lap_time_sec, lap_time_sec) {
            (_, None) => self.zones.is_empty(),
            (None, Some(_)) => true,
            (Some(best), Some(curr)) => curr > 0.0 && curr < best,
        };
        if !should_update {
            return;
        }

        let extracted = extract_zones_from_samples(samples, track_length_m);
        if !extracted.is_empty() {
            self.zones = extracted;
            if let Some(t) = lap_time_sec.filter(|&v| v > 0.0) {
                self.best_lap_time_sec = Some(t);
            }
        }
    }

    pub fn evaluate_detailed(
        &self,
        lap_distance_m: f32,
        track_length_m: f32,
        input: &WheelTelemetryInputs,
    ) -> BrakingAlertSnapshot {
        let (wheels, eff_grip, off_track_wheels) = diagnose_wheels(input);
        let wheel_grip_pct = [
            wheels[0].grip_pct,
            wheels[1].grip_pct,
            wheels[2].grip_pct,
            wheels[3].grip_pct,
        ];
        let effective_grip_pct = eff_grip * 100.0;
        let speed_ms = (input.speed_kmh / 3.6).max(0.0);

        let candidate = self
            .zones
            .iter()
            .filter_map(|z| {
                let dist_to_apex = forward_track_dist(lap_distance_m, z.apex_dist_m, track_length_m);
                if dist_to_apex > 2.0 && dist_to_apex < 360.0 && speed_ms > z.apex_speed_ms + 3.0 {
                    Some((dist_to_apex, z))
                } else {
                    None
                }
            })
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        if let Some((dist_to_apex, zone)) = candidate {
            let grip_ratio = (eff_grip / zone.ref_grip.max(0.5)).clamp(0.30, 1.08);
            let avail_decel = (zone.ref_decel_ms2 * grip_ratio).max(3.5);
            let reaction_lead_m = speed_ms * 0.18;
            let d_req = ((speed_ms * speed_ms - zone.apex_speed_ms * zone.apex_speed_ms).max(0.0)
                / (2.0 * avail_decel))
                + reaction_lead_m;
            let dist_to_brake_m = dist_to_apex - d_req;
            let ref_span_m =
                forward_track_dist(zone.brake_start_dist_m, zone.apex_dist_m, track_length_m)
                    .max(15.0);
            let early_shift_m = d_req - ref_span_m;
            let speed_delta_kmh = input.speed_kmh - (zone.entry_speed_ms * 3.6);

            let (level, urgency_norm) = if dist_to_brake_m > 85.0 {
                (BrakeAlertLevel::Idle, 0.0)
            } else if dist_to_brake_m > 18.0 {
                let u = ((85.0 - dist_to_brake_m) / 67.0 * 0.65).clamp(0.05, 0.65);
                (BrakeAlertLevel::Prepare, u)
            } else if dist_to_brake_m >= -6.0 {
                if dist_to_brake_m <= 2.0
                    && input.brake_pct < 20.0
                    && speed_ms > zone.apex_speed_ms + 7.0
                {
                    (BrakeAlertLevel::OverspeedCritical, 1.0)
                } else {
                    let u = (0.65 + (18.0 - dist_to_brake_m) / 24.0 * 0.35).clamp(0.65, 0.98);
                    (BrakeAlertLevel::BrakeNow, u)
                }
            } else {
                (BrakeAlertLevel::OverspeedCritical, 1.0)
            };

            let primary_cause_label =
                select_primary_cause(&wheels, early_shift_m, speed_delta_kmh);

            return BrakingAlertSnapshot {
                level,
                effective_grip_pct,
                wheel_grip_pct,
                wheels,
                primary_cause_label,
                off_track_wheels,
                zones_learned: self.zones.len(),
                corner_label: Some(zone.corner_id.clone()),
                dist_to_brake_m: Some(dist_to_brake_m),
                early_shift_m,
                speed_delta_kmh,
                target_apex_kmh: Some(zone.apex_speed_ms * 3.6),
                urgency_norm,
            };
        }

        let primary_cause_label = select_primary_cause(&wheels, 0.0, 0.0);

        if self.zones.is_empty()
            && input.brake_pct >= 50.0
            && (effective_grip_pct < 76.0 || off_track_wheels > 0)
        {
            return BrakingAlertSnapshot {
                level: BrakeAlertLevel::BrakeNow,
                effective_grip_pct,
                wheel_grip_pct,
                wheels,
                primary_cause_label,
                off_track_wheels,
                zones_learned: 0,
                corner_label: None,
                dist_to_brake_m: None,
                early_shift_m: 0.0,
                speed_delta_kmh: 0.0,
                target_apex_kmh: None,
                urgency_norm: 0.85,
            };
        }

        BrakingAlertSnapshot {
            level: BrakeAlertLevel::Idle,
            effective_grip_pct,
            wheel_grip_pct,
            wheels,
            primary_cause_label,
            off_track_wheels,
            zones_learned: self.zones.len(),
            corner_label: None,
            dist_to_brake_m: None,
            early_shift_m: 0.0,
            speed_delta_kmh: 0.0,
            target_apex_kmh: None,
            urgency_norm: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &self,
        lap_distance_m: f32,
        track_length_m: f32,
        speed_kmh: f32,
        brake_pct: f32,
        raw_grip: [f32; 4],
        dirt: [f32; 4],
        flatspot: [i32; 4],
        mtrl: [i32; 4],
        temp_avg_c: [f32; 4],
        wear_pct: [f32; 4],
    ) -> BrakingAlertSnapshot {
        let input = WheelTelemetryInputs {
            speed_kmh,
            throttle_pct: 0.0,
            brake_pct,
            g_lat: 0.0,
            g_lon: 0.0,
            raw_grip,
            dirt,
            flatspot,
            mtrl,
            temp_zones_c: [
                [temp_avg_c[0]; 3],
                [temp_avg_c[1]; 3],
                [temp_avg_c[2]; 3],
                [temp_avg_c[3]; 3],
            ],
            temp_avg_c,
            pressure_kpa: [185.0; 4],
            wear_pct,
            tyre_speed_ms: [-1.0; 4],
            pressure_min_kpa: DEFAULT_PRESSURE_MIN_KPA,
            pressure_max_kpa: DEFAULT_PRESSURE_MAX_KPA,
        };
        self.evaluate_detailed(lap_distance_m, track_length_m, &input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_zone() -> BrakingZoneTarget {
        BrakingZoneTarget {
            corner_id: "T1".to_string(),
            brake_start_dist_m: 300.0,
            apex_dist_m: 400.0,
            entry_speed_ms: 60.0, // 216 km/h
            apex_speed_ms: 25.0,  // 90 km/h
            ref_decel_ms2: 14.875,
            ref_grip: 0.96,
        }
    }

    #[test]
    fn effective_grip_reflects_tire_grip_surface_and_dirt() {
        let (w_clean, eff_clean, off_clean) = compute_effective_grip(
            [0.98, 0.98, 0.96, 0.96],
            [0.0; 4],
            [0; 4],
            [1; 4],
            [88.0; 4],
            [95.0; 4],
        );
        assert_eq!(off_clean, 0);
        assert!(eff_clean > 0.96);
        assert!((w_clean[0] - 0.98).abs() < 1e-4);

        let (_, eff_grass, off_grass) = compute_effective_grip(
            [0.98, 0.98, 0.96, 0.96],
            [0.5, 0.0, 0.0, 0.0],
            [1, 0, 0, 0],
            [2, 1, 1, 1],
            [88.0; 4],
            [95.0; 4],
        );
        assert_eq!(off_grass, 1);
        assert!(eff_grass < eff_clean - 0.12);
    }

    #[test]
    fn overspeed_shifts_braking_point_earlier_quadratically() {
        let mut tracker = BrakingTracker::new();
        tracker.set_zones(vec![sample_zone()]);

        let normal = tracker.evaluate(
            260.0, 3629.0, 216.0, 0.0, [0.96; 4], [0.0; 4], [0; 4], [1; 4], [88.0; 4], [95.0; 4],
        );
        let fast = tracker.evaluate(
            260.0, 3629.0, 236.0, 0.0, [0.96; 4], [0.0; 4], [0; 4], [1; 4], [88.0; 4], [95.0; 4],
        );

        assert!(fast.early_shift_m > normal.early_shift_m + 18.0);
        assert!(fast.dist_to_brake_m.unwrap() < normal.dist_to_brake_m.unwrap() - 18.0);
        assert!((fast.speed_delta_kmh - 20.0).abs() < 0.2);
    }

    #[test]
    fn low_grip_shifts_braking_point_and_triggers_overspeed_critical_without_braking() {
        let mut tracker = BrakingTracker::new();
        tracker.set_zones(vec![sample_zone()]);

        let alert = tracker.evaluate(
            290.0, 3629.0, 216.0, 0.0, [0.68; 4], [0.0; 4], [0; 4], [1; 4], [60.0; 4], [95.0; 4],
        );
        assert_eq!(alert.level, BrakeAlertLevel::OverspeedCritical);
        assert!(alert.early_shift_m > 30.0);
        assert!((alert.urgency_norm - 1.0).abs() < 1e-4);
    }

    #[test]
    fn diagnoses_individual_wheel_causes_lock_dirt_low_psi_and_overspeed() {
        let input = WheelTelemetryInputs {
            speed_kmh: 144.0, // 40 m/s
            throttle_pct: 0.0,
            brake_pct: 80.0,
            g_lat: 1.1,
            g_lon: -1.0,
            raw_grip: [0.95, 0.94, 0.95, 0.85],
            dirt: [0.0, 0.15, 0.0, 0.0],
            flatspot: [0; 4],
            mtrl: [1; 4],
            temp_zones_c: [[88.0; 3], [88.0; 3], [88.0; 3], [88.0; 3]],
            temp_avg_c: [88.0; 4],
            pressure_kpa: [185.0, 185.0, 168.0, 185.0],
            wear_pct: [95.0; 4],
            tyre_speed_ms: [32.0, 40.0, 40.0, 40.0], // FL locked (-20%)
            pressure_min_kpa: 176.0,
            pressure_max_kpa: 195.0,
        };

        let (wheels, _, _) = diagnose_wheels(&input);
        assert_eq!(wheels[0].cause, GripLossCause::WheelLock);
        assert_eq!(wheels[0].badge, "LOCK");
        assert_eq!(wheels[1].cause, GripLossCause::DirtyTread);
        assert_eq!(wheels[1].badge, "SUCIO");
        assert_eq!(wheels[2].cause, GripLossCause::LowPressure);
        assert_eq!(wheels[2].badge, "PSI ↓");
        assert_eq!(wheels[2].pressure_state, PressureState::Low);
        assert_eq!(wheels[3].cause, GripLossCause::CornerOverspeed);
        assert_eq!(wheels[3].badge, "VEL/SLIP");
    }

    #[test]
    fn diagnoses_high_pressure_and_thermal_crown_ballooning() {
        let input = WheelTelemetryInputs {
            speed_kmh: 180.0,
            throttle_pct: 100.0,
            brake_pct: 0.0,
            g_lat: 0.1,
            g_lon: 0.2,
            raw_grip: [0.96; 4],
            dirt: [0.0; 4],
            flatspot: [0; 4],
            mtrl: [1; 4],
            temp_zones_c: [
                [85.0, 96.0, 86.0], // thermal crown ballooning near max kPa
                [88.0, 88.0, 88.0], // explicit over-pressure kPa
                [88.0; 3],
                [88.0; 3],
            ],
            temp_avg_c: [89.0, 88.0, 88.0, 88.0],
            pressure_kpa: [192.0, 205.0, 185.0, 185.0],
            wear_pct: [95.0; 4],
            tyre_speed_ms: [50.0; 4],
            pressure_min_kpa: 176.0,
            pressure_max_kpa: 195.0,
        };

        let (wheels, _, _) = diagnose_wheels(&input);
        assert_eq!(wheels[0].cause, GripLossCause::HighPressure);
        assert_eq!(wheels[0].pressure_state, PressureState::High);
        assert_eq!(wheels[1].cause, GripLossCause::HighPressure);
        assert_eq!(wheels[1].badge, "PSI ↑");
        assert_eq!(wheels[2].cause, GripLossCause::Optimal);
    }

    #[test]
    fn primary_cause_distinguishes_pure_overspeed_from_wheel_fault() {
        let mut tracker = BrakingTracker::new();
        tracker.set_zones(vec![sample_zone()]);
        let input = WheelTelemetryInputs {
            speed_kmh: 236.0, // +20 km/h over ref entry speed
            throttle_pct: 100.0,
            brake_pct: 0.0,
            g_lat: 0.0,
            g_lon: 0.0,
            raw_grip: [0.97; 4],
            dirt: [0.0; 4],
            flatspot: [0; 4],
            mtrl: [1; 4],
            temp_zones_c: [[88.0; 3]; 4],
            temp_avg_c: [88.0; 4],
            pressure_kpa: [185.0; 4],
            wear_pct: [95.0; 4],
            tyre_speed_ms: [65.5; 4],
            pressure_min_kpa: 176.0,
            pressure_max_kpa: 195.0,
        };
        let alert = tracker.evaluate_detailed(260.0, 3629.0, &input);
        assert_eq!(alert.primary_cause_label.as_deref(), Some("EXCESO VEL"));
    }
}
