//! Stateful Latin American Spanish Race Engineer rule engine.
//!
//! Emits non-blocking voice messages and low-latency braking beeps for:
//! - Braking-point preventive beeps (800 Hz, 60 ms)
//! - Yellow flag hazard localization (ahead + distance vs behind)
//! - Practice pre-race fuel alerts (too short / overloaded + estimated total race laps)
//! - Sector time deltas (`|delta| >= 0.05 s`)
//! - Opponent gap trends per sector (ahead & behind closing / pulling away)
//! - Tyre thermal state (cold / optimal / hot / critical > 115°C with 6°C hysteresis)
//! - Practice hot tire pressure advice (raise/lower front or rear PSI)
//! - Lap completion summary (current position + laps/minutes remaining)
//! - Critical damage & low-fuel reserve alerts

use std::time::{Duration, Instant};

use crate::core::telemetry::braking::{BrakeAlertLevel, BrakingAlertSnapshot};
use crate::core::telemetry::damage::DamageDiagnosticSnapshot;
use crate::core::telemetry::fuel::{FuelLoadAlert, FuelStrategySnapshot};
use crate::core::telemetry::opponents::RelativeDriverEntry;
use crate::core::telemetry::r3e_binding::R3E_SESSION_RACE;
use crate::core::telemetry::validator::ValidatedFrame;

use super::audio_engine::AudioEngineHandle;
use super::priority_queue::AudioPriority;

const THERMAL_HYSTERESIS_C: f32 = 6.0;
const CRITICAL_TEMP_C: f32 = 115.0;
const HOT_TEMP_C: f32 = 105.0;
const OPTIMAL_LOW_C: f32 = 75.0;
const COLD_TEMP_C: f32 = 70.0;

#[derive(Debug, Default)]
pub struct RaceEngineerTracker {
    prev_brake_level: BrakeAlertLevel,
    last_brake_beep: Option<Instant>,
    prev_yellow_active: bool,
    last_yellow_ahead_alert: Option<Instant>,
    prev_sector: i32,
    prev_completed_laps: i32,
    prev_gap_ahead_sec: Option<f32>,
    prev_gap_behind_sec: Option<f32>,
    prev_fuel_alert: FuelLoadAlert,
    last_practice_fuel_alert: Option<Instant>,
    critical_fuel_warned: bool,
    tyres_were_cold: bool,
    tyres_optimal_announced: bool,
    hot_alarm_latched: bool,
    critical_alarm_latched: bool,
    last_pressure_advice: Option<Instant>,
    prev_damage_repair_rec: bool,
    prev_max_damage_pct: f32,
}

impl RaceEngineerTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Evaluates one validated telemetry frame against all race-engineer rules.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self,
        now: Instant,
        frame: &ValidatedFrame,
        fuel: &FuelStrategySnapshot,
        relative: &[RelativeDriverEntry],
        braking: &BrakingAlertSnapshot,
        damage: &DamageDiagnosticSnapshot,
        pressure_min_kpa: f32,
        pressure_max_kpa: f32,
        audio: &AudioEngineHandle,
    ) {
        audio.update_driving_context(frame.brake_pct, frame.g_lon);

        if frame.game_in_menus || frame.game_paused || frame.track_id <= 0 {
            return;
        }

        // 1. Preventive braking beep (800 Hz, 60 ms)
        let enter_brake = matches!(
            braking.level,
            BrakeAlertLevel::BrakeNow | BrakeAlertLevel::OverspeedCritical
        ) && !matches!(
            self.prev_brake_level,
            BrakeAlertLevel::BrakeNow | BrakeAlertLevel::OverspeedCritical
        );
        if enter_brake {
            let cooldown_ok = self
                .last_brake_beep
                .map(|t| now.duration_since(t) >= Duration::from_secs(2))
                .unwrap_or(true);
            if cooldown_ok {
                let prio = if braking.level == BrakeAlertLevel::OverspeedCritical {
                    AudioPriority::Critical
                } else {
                    AudioPriority::Warning
                };
                audio.submit_beep(800, 60, prio);
                self.last_brake_beep = Some(now);
            }
        }
        self.prev_brake_level = braking.level;

        // 2. Yellow flag direction (ahead vs behind using circular distance)
        if frame.flag_yellow {
            let new_yellow = !self.prev_yellow_active;
            let repeat_ok = self
                .last_yellow_ahead_alert
                .map(|t| now.duration_since(t) >= Duration::from_secs(20))
                .unwrap_or(true);
            if new_yellow || repeat_ok {
                if let Some(msg) = classify_yellow_flag(
                    frame.lap_distance_m,
                    frame.closest_yellow_distance_m,
                    frame.track_length_m,
                ) {
                    audio.submit_speech(msg.0, "FLAG", msg.1);
                    self.last_yellow_ahead_alert = Some(now);
                }
            }
        }
        self.prev_yellow_active = frame.flag_yellow;

        // 3. Critical low-fuel reserve (< 1.5 laps)
        if let Some(exact_laps) = fuel.laps_remaining_exact {
            if exact_laps < 1.5 && !self.critical_fuel_warned && !frame.in_pitlane {
                self.critical_fuel_warned = true;
                audio.submit_speech(
                    AudioPriority::Critical,
                    "FUEL",
                    "¡Alerta de combustible! Menos de una vuelta y media restante.",
                );
            } else if exact_laps >= 2.2 {
                self.critical_fuel_warned = false;
            }
        }

        // 4. Practice / Qualify pre-race fuel check (short / overloaded + race laps)
        let is_race = frame.session_type == R3E_SESSION_RACE;
        if !is_race && matches!(fuel.load_alert, FuelLoadAlert::Short | FuelLoadAlert::Overloaded) {
            let changed = fuel.load_alert != self.prev_fuel_alert;
            let cooldown_ok = self
                .last_practice_fuel_alert
                .map(|t| now.duration_since(t) >= Duration::from_secs(75))
                .unwrap_or(true);
            if changed || cooldown_ok {
                let target = fuel.race_target_label.as_deref().unwrap_or("la carrera");
                let total_laps_txt = fuel
                    .race_target_laps
                    .map(|l| format!(" (aprox {} vueltas)", l.ceil() as i32))
                    .unwrap_or_default();
                let delta = fuel.fuel_delta_vs_target_l.unwrap_or(0.0);
                let text = match fuel.load_alert {
                    FuelLoadAlert::Short => format!(
                        "Combustible bajo para {target}{total_laps_txt}. Te faltan {:.1} litros.",
                        delta.abs()
                    ),
                    FuelLoadAlert::Overloaded => format!(
                        "Vas cargado de más para {target}{total_laps_txt}. Te sobran {:.1} litros, unos {:.0} kilos extra.",
                        delta.abs(),
                        fuel.fuel_extra_weight_kg
                    ),
                    _ => String::new(),
                };
                if !text.is_empty() {
                    audio.submit_speech(AudioPriority::Warning, "FUEL_PREP", text);
                    self.last_practice_fuel_alert = Some(now);
                }
            }
        }
        self.prev_fuel_alert = fuel.load_alert;

        // 5. Damage received + aerodynamic/suspension consequences (and pit repair confirmation)
        let max_dmg = damage.total_max_damage_pct;
        if max_dmg >= self.prev_max_damage_pct + 2.0
            || (damage.repair_recommended && !self.prev_damage_repair_rec)
        {
            let prio = if damage.repair_recommended || max_dmg >= 15.0 {
                AudioPriority::Critical
            } else {
                AudioPriority::Warning
            };
            let text = build_damage_callout(damage);
            audio.submit_speech(prio, "DAMAGE", text);
        } else if self.prev_max_damage_pct >= 5.0 && max_dmg < 2.0 {
            audio.submit_speech(
                AudioPriority::Info,
                "DAMAGE",
                "Auto reparado en boxes, daños en cero.",
            );
        }
        self.prev_damage_repair_rec = damage.repair_recommended;
        self.prev_max_damage_pct = max_dmg;

        // 6. Tyre thermal state with 6°C hysteresis
        let max_temp = frame.tyre_temp_avg_c.iter().copied().fold(0.0f32, f32::max);
        let avg_temp: f32 = frame.tyre_temp_avg_c.iter().sum::<f32>() / 4.0;
        if max_temp > CRITICAL_TEMP_C && !self.critical_alarm_latched {
            self.critical_alarm_latched = true;
            audio.submit_speech(
                AudioPriority::Critical,
                "TYRE_TEMP",
                "¡Neumáticos sobrecalentados por encima de 115 grados! Baja el ritmo.",
            );
        } else if max_temp < CRITICAL_TEMP_C - THERMAL_HYSTERESIS_C {
            self.critical_alarm_latched = false;
        }

        if max_temp > HOT_TEMP_C && !self.hot_alarm_latched && !self.critical_alarm_latched {
            self.hot_alarm_latched = true;
            audio.submit_speech(
                AudioPriority::Warning,
                "TYRE_TEMP",
                "Neumáticos calientes, cuida la tracción en salida de curva.",
            );
        } else if max_temp < HOT_TEMP_C - THERMAL_HYSTERESIS_C {
            self.hot_alarm_latched = false;
        }

        if avg_temp > 25.0 && avg_temp < COLD_TEMP_C {
            self.tyres_were_cold = true;
            self.tyres_optimal_announced = false;
        } else if self.tyres_were_cold
            && !self.tyres_optimal_announced
            && avg_temp >= OPTIMAL_LOW_C
            && max_temp <= 95.0
        {
            self.tyres_optimal_announced = true;
            audio.submit_speech(
                AudioPriority::Info,
                "TYRE_TEMP",
                "Neumáticos en temperatura óptima, ya puedes empujar.",
            );
        }

        // 7. Sector transitions: sector delta + rival closing/pulling away per sector
        let curr_sector = frame.track_sector;
        if self.prev_sector > 0 && curr_sector != self.prev_sector && curr_sector >= 1 {
            let completed_idx = match self.prev_sector {
                1 => 0usize,
                2 => 1usize,
                _ => 2usize,
            };
            let sector_name = match completed_idx {
                0 => "Sector uno",
                1 => "Sector dos",
                _ => "Sector tres",
            };
            let elapsed = if frame.sector_times_current[completed_idx] > 1.0 {
                frame.sector_times_current[completed_idx]
            } else {
                frame.sector_times_previous[completed_idx]
            };
            let best = frame.sector_times_best_self[completed_idx];
            if elapsed > 1.0 && best > 1.0 {
                let delta = elapsed - best;
                if delta.abs() >= 0.05 {
                    let tenths = (delta.abs() * 10.0).round() / 10.0;
                    let text = if delta < 0.0 {
                        format!("{sector_name}, {tenths:.1} segundos más rápido.")
                    } else {
                        format!("{sector_name}, {tenths:.1} segundos más lento.")
                    };
                    audio.submit_speech(AudioPriority::Info, "SECTOR", text);
                }
            }

            // Gap trend vs immediate rival ahead & behind
            let (gap_ahead, gap_behind) = extract_adjacent_gaps(relative);
            if let (Some(prev_a), Some(curr_a)) = (self.prev_gap_ahead_sec, gap_ahead) {
                let diff = curr_a - prev_a; // negative = closing in
                if diff <= -0.25 {
                    audio.submit_speech(
                        AudioPriority::Info,
                        "GAP_AHEAD",
                        format!(
                            "Te acercas al de adelante en el {}, {:.1} segundos recortados.",
                            sector_name.to_lowercase(),
                            diff.abs()
                        ),
                    );
                } else if diff >= 0.35 {
                    audio.submit_speech(
                        AudioPriority::Info,
                        "GAP_AHEAD",
                        format!(
                            "El de adelante se aleja en el {}.",
                            sector_name.to_lowercase()
                        ),
                    );
                }
            }
            if let (Some(prev_b), Some(curr_b)) = (self.prev_gap_behind_sec, gap_behind) {
                let diff = curr_b - prev_b; // negative = behind catching up
                if diff <= -0.25 {
                    audio.submit_speech(
                        AudioPriority::Info,
                        "GAP_BEHIND",
                        format!(
                            "Ojo, el de atrás te recorta {:.1} segundos en el {}.",
                            diff.abs(),
                            sector_name.to_lowercase()
                        ),
                    );
                } else if diff >= 0.35 {
                    audio.submit_speech(
                        AudioPriority::Info,
                        "GAP_BEHIND",
                        format!(
                            "Te alejas del de atrás en el {}.",
                            sector_name.to_lowercase()
                        ),
                    );
                }
            }
            self.prev_gap_ahead_sec = gap_ahead;
            self.prev_gap_behind_sec = gap_behind;
        }
        self.prev_sector = curr_sector;

        // 8. Lap completion: Position + laps/minutes remaining + practice tire pressure advice
        if frame.completed_laps > self.prev_completed_laps {
            let lap_num = frame.completed_laps;
            let pos = if frame.position > 0 {
                format!("P{}", frame.position)
            } else {
                "en pista".to_string()
            };
            let remaining_txt = if frame.number_of_laps > 0 {
                let left = (frame.number_of_laps - frame.completed_laps).max(0);
                format!("Faltan {left} vueltas.")
            } else if frame.session_time_remaining_sec > 0.0 {
                let mins = (frame.session_time_remaining_sec / 60.0).ceil() as i32;
                format!("Quedan {mins} minutos.")
            } else {
                String::new()
            };
            audio.submit_speech(
                AudioPriority::Info,
                "LAP",
                format!("Vuelta {lap_num} completada. Vas {pos}. {remaining_txt}"),
            );

            // Practice hot tire pressure advice after >= 1 completed lap
            if !is_race && lap_num >= 1 {
                let cooldown_ok = self
                    .last_pressure_advice
                    .map(|t| now.duration_since(t) >= Duration::from_secs(90))
                    .unwrap_or(true);
                if cooldown_ok {
                    if let Some(advice) = build_pressure_advice(
                        frame.tyre_pressure_kpa,
                        pressure_min_kpa,
                        pressure_max_kpa,
                    ) {
                        audio.submit_speech(AudioPriority::Info, "TYRE_PSI", advice);
                        self.last_pressure_advice = Some(now);
                    }
                }
            }
        }
        self.prev_completed_laps = frame.completed_laps;
    }
}

/// Computes signed circular distance to the closest yellow flag and returns `(priority, Spanish text)`.
pub fn classify_yellow_flag(
    self_dist_m: f32,
    yellow_dist_m: Option<f32>,
    track_length_m: f32,
) -> Option<(AudioPriority, String)> {
    let Some(y_dist) = yellow_dist_m else {
        return Some((
            AudioPriority::Warning,
            "Bandera amarilla en pista, precaución.".to_string(),
        ));
    };
    if track_length_m <= 10.0 {
        return Some((
            AudioPriority::Warning,
            "Bandera amarilla en pista, precaución.".to_string(),
        ));
    }
    let mut delta = y_dist - self_dist_m;
    let half = track_length_m * 0.5;
    while delta > half {
        delta -= track_length_m;
    }
    while delta < -half {
        delta += track_length_m;
    }

    if delta >= 0.0 && delta <= 600.0 {
        Some((
            AudioPriority::Critical,
            format!(
                "¡Bandera amarilla adelante! Precaución a {} metros.",
                delta.round() as i32
            ),
        ))
    } else if delta > 600.0 {
        Some((
            AudioPriority::Warning,
            "Bandera amarilla más adelante en el circuito.".to_string(),
        ))
    } else {
        Some((
            AudioPriority::Info,
            "Bandera amarilla atrás, sin peligro al frente.".to_string(),
        ))
    }
}

fn extract_adjacent_gaps(relative: &[RelativeDriverEntry]) -> (Option<f32>, Option<f32>) {
    let Some(self_idx) = relative.iter().position(|e| e.is_self) else {
        return (None, None);
    };
    let ahead = (self_idx > 0).then(|| relative[self_idx - 1].time_delta_sec.abs());
    let behind = (self_idx + 1 < relative.len()).then(|| relative[self_idx + 1].time_delta_sec.abs());
    (ahead, behind)
}

pub fn build_damage_callout(damage: &DamageDiagnosticSnapshot) -> String {
    use crate::core::telemetry::damage::AeroHandlingTendency;
    let mut parts = Vec::new();
    let header = if damage.repair_recommended {
        format!("Daño importante: {}.", damage.primary_summary)
    } else {
        format!("Daño recibido: {}.", damage.primary_summary)
    };
    parts.push(header);

    match damage.aero_control.tendency {
        AeroHandlingTendency::HighSpeedUndersteer => {
            parts.push("Tendrás subviraje en curvas rápidas.".to_string());
        }
        AeroHandlingTendency::HighSpeedOversteer => {
            parts.push("Tendrás sobreviraje en curvas rápidas.".to_string());
        }
        AeroHandlingTendency::StraightDragLoss => {
            parts.push("Perderás carga y velocidad punta.".to_string());
        }
        AeroHandlingTendency::Neutral => {}
    }

    if damage.aero_control.est_top_speed_loss_kmh >= 1.5 {
        parts.push(format!(
            "Pierdes unos {:.0} kilómetros por hora en recta.",
            damage.aero_control.est_top_speed_loss_kmh
        ));
    }
    if damage.aero_control.est_high_speed_brake_extend_m >= 2.0 {
        parts.push(format!(
            "Frena {:.0} metros antes.",
            damage.aero_control.est_high_speed_brake_extend_m
        ));
    }
    if damage.steering_pull_deg.abs() >= 1.5 {
        parts.push("El volante quedó torcido en recta.".to_string());
    }
    if damage.repair_recommended {
        parts.push("Conviene entrar a boxes.".to_string());
    }

    parts.join(" ")
}

pub fn build_pressure_advice(pressures_kpa: [f32; 4], min_kpa: f32, max_kpa: f32) -> Option<String> {
    if pressures_kpa.iter().any(|&p| !p.is_finite() || p < 80.0) {
        return None;
    }
    let front = (pressures_kpa[0] + pressures_kpa[1]) * 0.5;
    let rear = (pressures_kpa[2] + pressures_kpa[3]) * 0.5;
    let mut parts = Vec::new();

    if front < min_kpa {
        parts.push("sube presión adelante");
    } else if front > max_kpa {
        parts.push("baja presión adelante");
    }
    if rear < min_kpa {
        parts.push("sube presión atrás");
    } else if rear > max_kpa {
        parts.push("baja presión atrás");
    }

    if parts.is_empty() {
        None
    } else {
        Some(format!("En práctica: {}.", parts.join(" y ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_yellow_flag_ahead_vs_behind_with_wraparound() {
        let (p_ahead, t_ahead) = classify_yellow_flag(3500.0, Some(150.0), 3629.0).unwrap();
        assert_eq!(p_ahead, AudioPriority::Critical);
        assert!(t_ahead.contains("adelante"));

        let (p_behind, t_behind) = classify_yellow_flag(400.0, Some(150.0), 3629.0).unwrap();
        assert_eq!(p_behind, AudioPriority::Info);
        assert!(t_behind.contains("atrás"));
    }

    #[test]
    fn generates_practice_tire_pressure_advice() {
        let low_front = build_pressure_advice([168.0, 169.0, 185.0, 186.0], 176.0, 195.0).unwrap();
        assert!(low_front.contains("sube presión adelante"));

        let high_both = build_pressure_advice([200.0, 201.0, 199.0, 202.0], 176.0, 195.0).unwrap();
        assert!(high_both.contains("baja presión adelante"));
        assert!(high_both.contains("baja presión atrás"));

        assert_eq!(
            build_pressure_advice([184.0, 185.0, 183.0, 184.0], 176.0, 195.0),
            None
        );
    }

    #[test]
    fn builds_damage_callout_with_aero_and_braking_consequences() {
        let mut dmg = DamageDiagnosticSnapshot::default();
        dmg.repair_recommended = true;
        dmg.primary_summary = "Alerón Del. -18% · Susp. FL -11%".to_string();
        dmg.aero_control.tendency =
            crate::core::telemetry::damage::AeroHandlingTendency::HighSpeedUndersteer;
        dmg.aero_control.est_top_speed_loss_kmh = 4.7;
        dmg.aero_control.est_high_speed_brake_extend_m = 7.2;
        dmg.steering_pull_deg = 2.4;

        let msg = build_damage_callout(&dmg);
        assert!(msg.contains("subviraje"));
        assert!(msg.contains("5 kilómetros"));
        assert!(msg.contains("7 metros"));
        assert!(msg.contains("torcido"));
        assert!(msg.contains("boxes"));
    }
}
