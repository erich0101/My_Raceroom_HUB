//! Multi-car on-track Relative Timing (3 ahead + Self + 3 behind) and top-down
//! Proximity Radar extraction (`< 12.0 m` radius) from `$R3E::all_drivers_data_1`
//! (Section 6.3 Widgets 6 & 7).

use serde::{Deserialize, Serialize};

use super::delta::ReferenceLapCurve;
use super::r3e_binding::{decode_c_utf8, R3eShared, R3E_NUM_DRIVERS_MAX};

pub const RADAR_ACTIVATION_RADIUS_M: f32 = 12.0;
const RELATIVE_MAX_NAME_CHARS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelativeDriverEntry {
    pub place: i32,
    pub car_number: i32,
    pub driver_name: String,
    pub class_id: i32,
    pub time_delta_sec: f32,
    pub laps_diff: i32,
    pub in_pitlane: bool,
    pub is_self: bool,
    pub rating: Option<f32>,
    pub reputation: Option<f32>,
    pub last_lap_sec: Option<f32>,
    pub best_lap_sec: Option<f32>,
    /// Sector indicator states: 0 = pending, 1 = slower (amber), 2 = personal best (green), 3 = overall best (purple)
    pub sector_states: [u8; 3],
    pub tyre_subtype: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarContact {
    pub slot_id: i32,
    pub right_m: f32,
    pub forward_m: f32,
    pub distance_m: f32,
    pub relative_yaw_rad: f32,
    pub car_width_m: f32,
    pub car_length_m: f32,
    pub class_id: i32,
}

#[derive(Debug, Clone)]
pub struct OpponentsSnapshot {
    pub relative_entries: Vec<RelativeDriverEntry>,
    pub radar_contacts: Vec<RadarContact>,
    pub self_car_width_m: f32,
    pub self_car_length_m: f32,
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn sanitize_dim(val: f32, fallback: f32) -> f32 {
    if val.is_finite() && val > 0.5 && val < 10.0 {
        val
    } else {
        fallback
    }
}

/// Converts a world-space opponent offset `(dx, dz)` into player-local radar coordinates.
///
/// RaceRoom uses `Y = up`, and in car-local space at `yaw = 0`, `+X = left`, `+Z = back`,
/// meaning forward is `(0, -1)` and right is `(-1, 0)`.
pub fn world_to_local_radar(
    self_x: f32,
    self_z: f32,
    self_yaw: f32,
    opp_x: f32,
    opp_z: f32,
    opp_yaw: f32,
) -> (f32, f32, f32, f32) {
    let dx = opp_x - self_x;
    let dz = opp_z - self_z;
    let s = self_yaw.sin();
    let c = self_yaw.cos();
    let forward_m = -dx * s - dz * c;
    let right_m = -dx * c + dz * s;
    let distance_m = (dx * dx + dz * dz).sqrt();
    let relative_yaw_rad = opp_yaw - self_yaw;
    (right_m, forward_m, distance_m, relative_yaw_rad)
}

fn wrap_circular_delta(delta: f32, period: f32) -> f32 {
    if !delta.is_finite() || !period.is_finite() || period <= 0.0 || delta.abs() > period * 100.0 {
        return 0.0;
    }
    let half = period * 0.5;
    let wrapped = (delta + half).rem_euclid(period) - half;
    if wrapped <= -half {
        wrapped + period
    } else if wrapped.is_finite() {
        wrapped
    } else {
        0.0
    }
}

fn estimate_time_delta(
    delta_dist_m: f32,
    self_dist_m: f32,
    opp_dist_m: f32,
    self_speed_ms: f32,
    opp_speed_ms: f32,
    ref_curve: Option<&ReferenceLapCurve>,
) -> f32 {
    if let Some(curve) = ref_curve {
        if curve.times_sec.len() >= 2 && curve.lap_time_sec > 1.0 && curve.step_m > 0.0 {
            let sample_time = |d: f32| -> f32 {
                let max_idx = curve.times_sec.len() - 1;
                let scaled = (d / curve.step_m).clamp(0.0, max_idx as f32);
                let i0 = (scaled.floor() as usize).min(max_idx);
                let i1 = (i0 + 1).min(max_idx);
                let alpha = (scaled - i0 as f32).clamp(0.0, 1.0);
                curve.times_sec[i0] + (curve.times_sec[i1] - curve.times_sec[i0]) * alpha
            };
            let t_self = sample_time(self_dist_m);
            let t_opp = sample_time(opp_dist_m);
            let wrapped = wrap_circular_delta(t_opp - t_self, curve.lap_time_sec);
            if wrapped.is_finite() {
                return wrapped;
            }
        }
    }

    let avg_speed = ((self_speed_ms.max(0.0) + opp_speed_ms.max(0.0)) * 0.5).max(20.0);
    delta_dist_m / avg_speed
}

/// Extracts up to 3 cars ahead + Player + 3 cars behind and all radar contacts `< 12 m`.
pub fn extract_opponents_and_radar(
    raw: &R3eShared,
    track_length_m: f32,
    ref_curve: Option<&ReferenceLapCurve>,
) -> OpponentsSnapshot {
    let self_x = { raw.car_cg_location.x };
    let self_z = { raw.car_cg_location.z };
    let self_yaw = { raw.car_orientation.yaw };
    let self_slot = { raw.vehicle_info.slot_id };
    let self_user = { raw.player.user_id };
    let self_dist_m = { raw.lap_distance };
    let self_speed_ms = { raw.car_speed };
    let self_laps = { raw.completed_laps };
    let self_place = { raw.position };
    let self_car_number = { raw.vehicle_info.car_number };
    let self_class_id = { raw.vehicle_info.class_id };
    let self_name = truncate_chars(&decode_c_utf8(&raw.player_name), RELATIVE_MAX_NAME_CHARS);
    let self_width = sanitize_dim(raw.vehicle_info.car_width, 2.02);
    let self_length = sanitize_dim(raw.vehicle_info.car_length, 4.65);
    let overall_best_sectors = [
        raw.best_individual_sector_time_leader[0],
        raw.best_individual_sector_time_leader[1],
        raw.best_individual_sector_time_leader[2],
    ];

    let num_cars = ({ raw.num_cars }).clamp(0, R3E_NUM_DRIVERS_MAX as i32) as usize;
    let mut ahead: Vec<(f32, RelativeDriverEntry)> = Vec::new();
    let mut behind: Vec<(f32, RelativeDriverEntry)> = Vec::new();
    let mut radar_contacts: Vec<RadarContact> = Vec::new();
    let mut self_entry: Option<RelativeDriverEntry> = None;

    for idx in 0..num_cars {
        let entry = &raw.all_drivers_data_1[idx];
        let place = { entry.place };
        if place <= 0 {
            continue;
        }
        let opp_x = { entry.position.x };
        let opp_z = { entry.position.z };
        let opp_yaw = { entry.orientation.y };
        let opp_dist_m = { entry.lap_distance };
        let opp_speed_ms = { entry.car_speed };
        if !opp_x.is_finite()
            || !opp_z.is_finite()
            || !opp_yaw.is_finite()
            || !opp_dist_m.is_finite()
        {
            continue;
        }

        let slot_id = { entry.driver_info.slot_id };
        let user_id = { entry.driver_info.user_id };
        let (right_m, forward_m, distance_m, rel_yaw) =
            world_to_local_radar(self_x, self_z, self_yaw, opp_x, opp_z, opp_yaw);

        let is_self = (slot_id >= 0 && slot_id == self_slot)
            || (self_user > 0 && user_id == self_user)
            || (distance_m.is_finite() && distance_m < 0.25 && (opp_dist_m - self_dist_m).abs() < 1.0);

        let driver_name = truncate_chars(
            &decode_c_utf8(&entry.driver_info.name),
            RELATIVE_MAX_NAME_CHARS,
        );
        let car_number = { entry.driver_info.car_number };
        let class_id = { entry.driver_info.class_id };
        let laps_diff = { entry.completed_laps } - self_laps;
        let in_pitlane = { entry.in_pitlane } == 1;
        let rating_raw = entry.driver_info.rating;
        let rating = (rating_raw.is_finite() && rating_raw > 0.0).then_some(rating_raw);
        let rep_raw = entry.driver_info.reputation;
        let reputation = (rep_raw.is_finite() && rep_raw > 0.0).then_some(rep_raw);
        let s0 = entry.sector_time_previous_self[0];
        let s1 = entry.sector_time_previous_self[1];
        let s2 = entry.sector_time_previous_self[2];
        let last_lap_sec = if s0.is_finite() && s1.is_finite() && s2.is_finite() && s0 > 1.0 && s1 > 1.0 && s2 > 1.0 {
            Some(s0 + s1 + s2)
        } else {
            None
        };
        let b0 = entry.sector_time_best_self[0];
        let b1 = entry.sector_time_best_self[1];
        let b2 = entry.sector_time_best_self[2];
        let best_lap_sec = if b0.is_finite() && b1.is_finite() && b2.is_finite() && b0 > 1.0 && b1 > 1.0 && b2 > 1.0 {
            Some(b0 + b1 + b2)
        } else {
            None
        };
        let mut sector_states = [0u8; 3];
        for s in 0..3 {
            let curr = entry.sector_time_current_self[s];
            let prev = entry.sector_time_previous_self[s];
            let active = if curr.is_finite() && curr > 1.0 {
                Some(curr)
            } else if prev.is_finite() && prev > 1.0 {
                Some(prev)
            } else {
                None
            };
            if let Some(t) = active {
                let ov = overall_best_sectors[s];
                let pb = entry.sector_time_best_self[s];
                if ov.is_finite() && ov > 1.0 && t <= ov + 0.01 {
                    sector_states[s] = 3; // purple overall best
                } else if pb.is_finite() && pb > 1.0 && t <= pb + 0.01 {
                    sector_states[s] = 2; // green personal best
                } else {
                    sector_states[s] = 1; // amber slower
                }
            }
        }
        let tyre_subtype = { entry.tire_subtype_front };

        if is_self {
            self_entry = Some(RelativeDriverEntry {
                place,
                car_number,
                driver_name: if driver_name.is_empty() {
                    self_name.clone()
                } else {
                    driver_name
                },
                class_id,
                time_delta_sec: 0.0,
                laps_diff: 0,
                in_pitlane,
                is_self: true,
                rating,
                reputation,
                last_lap_sec,
                best_lap_sec,
                sector_states,
                tyre_subtype,
            });
            continue;
        }

        if distance_m.is_finite() && distance_m < RADAR_ACTIVATION_RADIUS_M {
            radar_contacts.push(RadarContact {
                slot_id,
                right_m,
                forward_m,
                distance_m,
                relative_yaw_rad: rel_yaw,
                car_width_m: sanitize_dim(entry.driver_info.car_width, 2.02),
                car_length_m: sanitize_dim(entry.driver_info.car_length, 4.65),
                class_id,
            });
        }

        if track_length_m > 1.0 && self_dist_m.is_finite() {
            let delta_dist_m = wrap_circular_delta(opp_dist_m - self_dist_m, track_length_m);
            let time_delta_sec = estimate_time_delta(
                delta_dist_m,
                self_dist_m,
                opp_dist_m,
                self_speed_ms,
                opp_speed_ms,
                ref_curve,
            );
            let rel = RelativeDriverEntry {
                place,
                car_number,
                driver_name,
                class_id,
                time_delta_sec,
                laps_diff,
                in_pitlane,
                is_self: false,
                rating,
                reputation,
                last_lap_sec,
                best_lap_sec,
                sector_states,
                tyre_subtype,
            };
            if delta_dist_m > 0.0 {
                ahead.push((delta_dist_m, rel));
            } else {
                behind.push((delta_dist_m, rel));
            }
        }
    }

    // Closest 3 ahead ordered farthest -> closest
    ahead.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut top_ahead: Vec<RelativeDriverEntry> = ahead.into_iter().take(3).map(|(_, e)| e).collect();
    top_ahead.reverse();

    // Closest 3 behind ordered closest -> farthest (delta_dist_m <= 0, so sort descending)
    behind.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let top_behind: Vec<RelativeDriverEntry> = behind.into_iter().take(3).map(|(_, e)| e).collect();

    let mut relative_entries = Vec::with_capacity(7);
    relative_entries.extend(top_ahead);
    if let Some(me) = self_entry {
        relative_entries.push(me);
    } else if self_place > 0 {
        relative_entries.push(RelativeDriverEntry {
            place: self_place,
            car_number: self_car_number,
            driver_name: self_name,
            class_id: self_class_id,
            time_delta_sec: 0.0,
            laps_diff: 0,
            in_pitlane: { raw.in_pitlane } == 1,
            is_self: true,
            rating: None,
            reputation: None,
            last_lap_sec: None,
            best_lap_sec: None,
            sector_states: [0; 3],
            tyre_subtype: { raw.tire_subtype_front },
        });
    }
    relative_entries.extend(top_behind);

    OpponentsSnapshot {
        relative_entries,
        radar_contacts,
        self_car_width_m: self_width,
        self_car_length_m: self_length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::telemetry::r3e_binding::{encode_c_utf8, R3eDriverData};
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn wrap_circular_delta_handles_extreme_values_without_looping() {
        assert_eq!(wrap_circular_delta(f32::MAX, 3600.0), 0.0);
        assert_eq!(wrap_circular_delta(-1.0e35, 3600.0), 0.0);
        assert_eq!(wrap_circular_delta(f32::NAN, 3600.0), 0.0);
        assert!((wrap_circular_delta(3590.0, 3600.0) - (-10.0)).abs() < 1e-3);
        assert!((wrap_circular_delta(-3590.0, 3600.0) - 10.0).abs() < 1e-3);
    }

    #[test]
    fn truncates_utf8_names_to_12_chars_safely() {
        assert_eq!(truncate_chars("Maximilian Götz", 12), "Maximilian G");
        assert_eq!(truncate_chars("Ángel Muñoz Fernández", 12), "Ángel Muñoz ");
        assert_eq!(truncate_chars("Short", 12), "Short");
    }

    #[test]
    fn world_to_local_radar_handles_cardinal_yaws() {
        // Yaw = 0 => Forward is (0, -1), Right is (-1, 0)
        let (r, f, d, _) = world_to_local_radar(0.0, 0.0, 0.0, -3.0, -6.0, 0.0);
        assert!((r - 3.0).abs() < 1e-4);
        assert!((f - 6.0).abs() < 1e-4);
        assert!((d - 45.0f32.sqrt()).abs() < 1e-4);

        // Yaw = -PI/2 => Forward is (+1, 0), Right is (0, -1) (right-handed Y-up cross: F x U)
        let (r2, f2, d2, _) = world_to_local_radar(0.0, 0.0, -FRAC_PI_2, 8.0, -2.5, -FRAC_PI_2);
        assert!((f2 - 8.0).abs() < 1e-3);
        assert!((r2 - 2.5).abs() < 1e-3);
        assert!((d2 - (64.0f32 + 6.25).sqrt()).abs() < 1e-3);
    }

    #[test]
    fn extracts_3_ahead_self_3_behind_across_sf_wraparound_and_radar_radius() {
        let mut raw = R3eShared::zeroed();
        let track_len = 3600.0f32;
        raw.layout_length = track_len;
        raw.position = 4;
        raw.completed_laps = 2;
        raw.lap_distance = 3590.0; // 10m before finish line
        raw.car_speed = 50.0;
        raw.vehicle_info.slot_id = 0;
        raw.vehicle_info.car_number = 92;
        raw.player_name = encode_c_utf8("Player Driver");
        raw.car_cg_location.x = 0.0;
        raw.car_cg_location.z = 0.0;
        raw.car_orientation.yaw = 0.0;

        let make_driver = |slot: i32, place: i32, name: &str, dist: f32, x: f32, z: f32| {
            let mut d: R3eDriverData = unsafe { std::mem::zeroed() };
            d.driver_info.slot_id = slot;
            d.driver_info.car_number = slot + 10;
            d.driver_info.name = encode_c_utf8(name);
            d.driver_info.class_id = 1703;
            d.place = place;
            d.lap_distance = dist;
            d.completed_laps = 2;
            d.car_speed = 50.0;
            d.position.x = x;
            d.position.z = z;
            d.orientation.y = 0.0;
            d
        };

        raw.num_cars = 9;
        raw.all_drivers_data_1[0] = make_driver(0, 4, "Player Driver", 3590.0, 0.0, 0.0);
        // 4 cars ahead (wrapping past 3600 m!)
        raw.all_drivers_data_1[1] = make_driver(1, 3, "Close Ahead", 5.0, -2.2, -5.0); // +15m track, ~5.5m radar
        raw.all_drivers_data_1[2] = make_driver(2, 2, "Second Ahead", 45.0, 0.0, -45.0); // +55m
        raw.all_drivers_data_1[3] = make_driver(3, 1, "Third Ahead", 90.0, 0.0, -90.0); // +100m
        raw.all_drivers_data_1[4] = make_driver(4, 9, "Far Ahead Car", 200.0, 0.0, -200.0); // +210m (excluded)
        // 4 cars behind
        raw.all_drivers_data_1[5] = make_driver(5, 5, "Side By Side", 3588.0, 2.4, 2.0); // -2m track, ~3.1m radar
        raw.all_drivers_data_1[6] = make_driver(6, 6, "Second Behind", 3540.0, 0.0, 50.0); // -50m
        raw.all_drivers_data_1[7] = make_driver(7, 7, "Third Behind", 3490.0, 0.0, 100.0); // -100m
        raw.all_drivers_data_1[8] = make_driver(8, 8, "Far Behind", 3400.0, 0.0, 190.0); // -190m (excluded)

        let snap = extract_opponents_and_radar(&raw, track_len, None);
        assert_eq!(snap.relative_entries.len(), 7);
        assert_eq!(snap.relative_entries[0].driver_name, "Third Ahead");
        assert_eq!(snap.relative_entries[1].driver_name, "Second Ahead");
        assert_eq!(snap.relative_entries[2].driver_name, "Close Ahead");
        assert!(snap.relative_entries[2].time_delta_sec > 0.0);
        assert!(snap.relative_entries[3].is_self);
        assert_eq!(snap.relative_entries[4].driver_name, "Side By Side");
        assert!(snap.relative_entries[4].time_delta_sec < 0.0);
        assert_eq!(snap.relative_entries[5].driver_name, "Second Behin"); // truncated to 12 chars
        assert_eq!(snap.relative_entries[6].driver_name, "Third Behind");

        assert_eq!(snap.radar_contacts.len(), 2);
        assert!(snap.radar_contacts.iter().all(|c| c.distance_m < 12.0));
    }
}
