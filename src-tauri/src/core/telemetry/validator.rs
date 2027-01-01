//! Frame validation, physical unit conversion, and distance transition classification
//! for `$R3E` shared memory frames (Sections 4.2, 4.3, 4.4, and 11.2).

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::r3e_binding::{
    decode_c_utf8, R3eShared, R3E_MIN_SUPPORTED_VERSION_MAJOR, R3E_TIRE_INDEX_MAX,
    R3E_TIRE_TEMP_INDEX_MAX,
};

const GRAVITY_MS2: f32 = 9.80665;

/// Maximum per-frame distance jump tolerated outside a valid finish-line crossing (Section 4.2).
pub const MAX_SINGLE_FRAME_JUMP_M: f32 = 200.0;

/// Negative distance jump outside finish zone classified as pit/track teleport (Section 11.2).
pub const TELEPORT_RESET_THRESHOLD_M: f32 = -300.0;

#[derive(Debug, Error, PartialEq)]
pub enum ValidationError {
    #[error("Unsupported $R3E major version: {0} (minimum required: {R3E_MIN_SUPPORTED_VERSION_MAJOR})")]
    UnsupportedVersion(i32),
    #[error("Non-finite float value (NaN or Infinity) in field '{0}'")]
    NonFiniteValue(&'static str),
    #[error("Invalid track length: {0} m (must be > 0.0)")]
    InvalidTrackLength(f32),
    #[error("Negative lap distance on track: {0} m")]
    NegativeLapDistance(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceTransition {
    NormalAdvance,
    FinishLineCrossing,
    TeleportOrReset,
    CorruptDistanceJump,
}

/// Validated, properly aligned representation of one `$R3E` snapshot with converted units.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidatedFrame {
    pub version_major: i32,
    pub version_minor: i32,
    pub game_paused: bool,
    pub game_in_menus: bool,
    pub in_pitlane: bool,
    pub session_type: i32,
    pub session_phase: i32,
    pub session_length_format: i32,
    pub number_of_laps: i32,
    pub race_session_laps: [i32; 3],
    pub race_session_minutes: [i32; 3],
    pub session_time_remaining_sec: f32,
    pub position: i32,
    pub track_id: i32,
    pub layout_id: i32,
    pub track_name: String,
    pub layout_name: String,
    pub track_length_m: f32,
    pub lap_distance_fraction: f32,
    pub ambient_temp_c: Option<f32>,
    pub track_temp_c: Option<f32>,
    pub car_id: i32,
    pub car_name: String,
    pub player_name: String,
    pub completed_laps: i32,
    pub lap_distance_m: f32,
    pub lap_time_current_sec: f32,
    pub lap_time_best_sec: f32,
    pub lap_time_previous_sec: f32,
    pub sector_times_current: [f32; 3],
    pub sector_times_previous: [f32; 3],
    pub sector_times_best_self: [f32; 3],
    pub track_sector: i32,
    pub current_lap_valid: bool,
    pub cut_track_warnings: i32,
    pub incident_points: i32,
    pub black_flag: bool,
    pub flag_yellow: bool,
    pub closest_yellow_distance_m: Option<f32>,
    pub flag_blue: bool,
    pub flag_white: bool,
    pub flag_checkered: bool,
    pub flag_black_and_white: bool,
    pub flag_green: bool,
    pub speed_kmh: f32,
    pub rpm: f32,
    pub max_rpm: f32,
    pub upshift_rpm: f32,
    pub gear: i32,
    pub throttle_pct: f32,
    pub brake_pct: f32,
    pub clutch_pct: f32,
    pub steer_norm: f32,
    pub steer_wheel_range_deg: i32,
    pub steer_angle_deg: f32,
    pub tc_active: bool,
    pub abs_active: bool,
    pub tc_setting: i32,
    pub abs_setting: i32,
    pub time_delta_best_self_sec: Option<f32>,
    pub g_lat: f32,
    pub g_lon: f32,
    pub fuel_left_l: f32,
    pub fuel_capacity_l: f32,
    pub sim_fuel_per_lap_l: Option<f32>,
    pub lap_time_best_leader_sec: Option<f32>,
    pub tyre_temp_zones_c: [[f32; 3]; 4],
    pub tyre_temp_avg_c: [f32; 4],
    pub tyre_pressure_kpa: [f32; 4],
    pub tyre_wear_pct: [f32; 4],
    pub tyre_grip: [f32; 4],
    pub tyre_dirt: [f32; 4],
    pub tyre_flatspot: [i32; 4],
    pub tyre_on_mtrl: [i32; 4],
    pub tyre_speed_ms: [f32; 4],
    pub tyre_load_n: [f32; 4],
    pub brake_temp_c: [f32; 4],
    pub damage_engine_integrity: Option<f32>,
    pub damage_transmission_integrity: Option<f32>,
    pub damage_aero_integrity: Option<f32>,
    pub damage_suspension_integrity: Option<f32>,
    pub current_downforce_n: Option<f32>,
    pub front_wing_height_mm: Option<f32>,
    pub ride_height_mm: [Option<f32>; 4],
    pub suspension_deflection_mm: [Option<f32>; 4],
    pub camber_deg: [Option<f32>; 4],
}

fn parse_integrity(value: f32) -> Option<f32> {
    (value.is_finite() && value >= 0.0).then_some(value.clamp(0.0, 1.0))
}

fn ensure_finite(value: f32, field: &'static str) -> Result<f32, ValidationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ValidationError::NonFiniteValue(field))
    }
}

/// Validates and converts a packed `R3eShared` block into an aligned `ValidatedFrame`.
pub fn validate_raw_frame(raw: &R3eShared) -> Result<ValidatedFrame, ValidationError> {
    let version_major = { raw.version_major };
    let version_minor = { raw.version_minor };
    if version_major < R3E_MIN_SUPPORTED_VERSION_MAJOR {
        return Err(ValidationError::UnsupportedVersion(version_major));
    }

    let game_paused = { raw.game_paused } == 1;
    let game_in_menus = { raw.game_in_menus } == 1;
    let game_player_in_garage = { raw.game_player_in_garage } == 1;
    let in_pitlane = { raw.in_pitlane } == 1;

    let session_type = { raw.session_type };
    let session_phase = { raw.session_phase };
    let session_length_format = { raw.session_length_format };
    let number_of_laps = { raw.number_of_laps };
    let race_session_laps = [
        raw.race_session_laps[0],
        raw.race_session_laps[1],
        raw.race_session_laps[2],
    ];
    let race_session_minutes = [
        raw.race_session_minutes[0],
        raw.race_session_minutes[1],
        raw.race_session_minutes[2],
    ];
    let session_time_remaining_raw = { raw.session_time_remaining };
    let session_time_remaining_sec = if session_time_remaining_raw.is_finite() {
        session_time_remaining_raw
    } else {
        -1.0
    };
    let position = { raw.position };
    let track_id = { raw.track_id };
    let layout_id = { raw.layout_id };
    let track_length_m = ensure_finite(raw.layout_length, "layout_length")?;

    let is_waiting_or_menu = game_in_menus || game_player_in_garage || track_id <= 0;

    let lap_distance_raw = ensure_finite(raw.lap_distance, "lap_distance")?;
    let lap_time_current_sec =
        ensure_finite(raw.lap_time_current_self, "lap_time_current_self")?;
    let lap_time_best_sec = ensure_finite(raw.lap_time_best_self, "lap_time_best_self")?;
    let lap_time_previous_sec =
        ensure_finite(raw.lap_time_previous_self, "lap_time_previous_self")?;

    let car_speed = ensure_finite(raw.car_speed, "car_speed")?;
    let engine_rps = ensure_finite(raw.engine_rps, "engine_rps")?;
    let max_engine_rps = ensure_finite(raw.max_engine_rps, "max_engine_rps")?;
    let upshift_rps = ensure_finite(raw.upshift_rps, "upshift_rps")?;
    let fuel_left_raw = ensure_finite(raw.fuel_left, "fuel_left")?;
    let fuel_capacity_raw = ensure_finite(raw.fuel_capacity, "fuel_capacity")?;
    let fuel_per_lap_raw = { raw.fuel_per_lap };
    let sim_fuel_per_lap_l =
        (fuel_per_lap_raw.is_finite() && fuel_per_lap_raw > 0.05).then_some(fuel_per_lap_raw);
    let leader_class_raw = { raw.lap_time_best_leader_class };
    let leader_overall_raw = { raw.lap_time_best_leader };
    let lap_time_best_leader_sec = if leader_class_raw.is_finite() && leader_class_raw > 1.0 {
        Some(leader_class_raw)
    } else if leader_overall_raw.is_finite() && leader_overall_raw > 1.0 {
        Some(leader_overall_raw)
    } else {
        None
    };

    let throttle_raw = ensure_finite(raw.throttle_raw, "throttle_raw")?;
    let brake_raw = ensure_finite(raw.brake_raw, "brake_raw")?;
    let clutch_raw = ensure_finite(raw.clutch_raw, "clutch_raw")?;
    let steer_input_raw = ensure_finite(raw.steer_input_raw, "steer_input_raw")?;
    let time_delta_best_raw = raw.time_delta_best_self;
    let time_delta_best_self_sec =
        (time_delta_best_raw.is_finite() && time_delta_best_raw > -999.0)
            .then_some(time_delta_best_raw);

    let acc_x = ensure_finite(raw.local_acceleration.x, "local_acceleration.x")?;
    let _acc_y = ensure_finite(raw.local_acceleration.y, "local_acceleration.y")?;
    let acc_z = ensure_finite(raw.local_acceleration.z, "local_acceleration.z")?;

    let mut tyre_temp_zones_c = [[0.0f32; R3E_TIRE_TEMP_INDEX_MAX]; R3E_TIRE_INDEX_MAX];
    let mut tyre_temp_avg_c = [0.0f32; R3E_TIRE_INDEX_MAX];
    let mut tyre_pressure_kpa = [0.0f32; R3E_TIRE_INDEX_MAX];
    let mut tyre_wear_pct = [100.0f32; R3E_TIRE_INDEX_MAX];
    let mut tyre_grip = [-1.0f32; R3E_TIRE_INDEX_MAX];
    let mut tyre_dirt = [0.0f32; R3E_TIRE_INDEX_MAX];
    let mut tyre_flatspot = [0i32; R3E_TIRE_INDEX_MAX];
    let mut tyre_on_mtrl = [1i32; R3E_TIRE_INDEX_MAX];
    let mut tyre_speed_ms = [-1.0f32; R3E_TIRE_INDEX_MAX];
    let mut tyre_load_n = [-1.0f32; R3E_TIRE_INDEX_MAX];
    let mut brake_temp_c = [0.0f32; R3E_TIRE_INDEX_MAX];
    let mut ride_height_mm = [None; R3E_TIRE_INDEX_MAX];
    let mut suspension_deflection_mm = [None; R3E_TIRE_INDEX_MAX];
    let mut camber_deg = [None; R3E_TIRE_INDEX_MAX];

    let damage_engine_integrity = parse_integrity(raw.car_damage.engine);
    let damage_transmission_integrity = parse_integrity(raw.car_damage.transmission);
    let damage_aero_integrity = parse_integrity(raw.car_damage.aerodynamics);
    let damage_suspension_integrity = parse_integrity(raw.car_damage.suspension);

    let df_raw = { raw.player.current_downforce };
    let current_downforce_n = (df_raw.is_finite() && df_raw >= 0.0).then_some(df_raw as f32);
    let fw_raw = { raw.player.front_wing_height };
    let front_wing_height_mm =
        (fw_raw.is_finite() && fw_raw >= 0.0).then_some((fw_raw * 1000.0) as f32);

    for i in 0..R3E_TIRE_INDEX_MAX {
        let mut sum = 0.0f32;
        let mut valid_zones = 0u32;
        for z in 0..R3E_TIRE_TEMP_INDEX_MAX {
            let t = ensure_finite(
                raw.tire_temp[i].current_temp[z],
                "tire_temp.current_temp",
            )?;
            let clamped = t.max(0.0);
            tyre_temp_zones_c[i][z] = clamped;
            if t >= 0.0 {
                sum += t;
                valid_zones += 1;
            }
        }
        tyre_temp_avg_c[i] = if valid_zones > 0 {
            sum / valid_zones as f32
        } else {
            0.0
        };

        let p = ensure_finite(raw.tire_pressure[i], "tire_pressure")?;
        tyre_pressure_kpa[i] = p.max(0.0);

        let w = ensure_finite(raw.tire_wear[i], "tire_wear")?;
        tyre_wear_pct[i] = if w < 0.0 {
            100.0
        } else {
            w.clamp(0.0, 1.0) * 100.0
        };

        let bt = ensure_finite(raw.brake_temp[i].current_temp, "brake_temp.current_temp")?;
        brake_temp_c[i] = bt.max(0.0);

        let g = ensure_finite(raw.tire_grip[i], "tire_grip")?;
        tyre_grip[i] = g;

        let d = ensure_finite(raw.tire_dirt[i], "tire_dirt")?;
        tyre_dirt[i] = d.max(0.0);

        tyre_flatspot[i] = raw.tire_flatspot[i];
        tyre_on_mtrl[i] = raw.tire_on_mtrl[i];

        let ts = ensure_finite(raw.tire_speed[i], "tire_speed")?;
        tyre_speed_ms[i] = if ts >= 0.0 { ts } else if ts <= -1.5 { ts.abs() } else { -1.0 };

        let tl = ensure_finite(raw.tire_load[i], "tire_load")?;
        tyre_load_n[i] = if tl >= 0.0 { tl } else { -1.0 };

        let rh = { raw.player.ride_height[i] };
        ride_height_mm[i] = (rh.is_finite() && rh >= 0.0).then_some((rh * 1000.0) as f32);

        let sd = { raw.player.suspension_deflection[i] };
        suspension_deflection_mm[i] =
            (sd.is_finite() && sd > -0.5).then_some((sd * 1000.0) as f32);

        let cb = { raw.player.camber[i] };
        camber_deg[i] =
            (cb.is_finite() && cb.abs() < 0.8).then_some((cb as f32).to_degrees());
    }

    let mut sector_times_current = [0.0f32; 3];
    let mut sector_times_previous = [0.0f32; 3];
    let mut sector_times_best_self = [0.0f32; 3];
    for s in 0..3 {
        sector_times_current[s] = ensure_finite(
            raw.sector_time_current_self[s],
            "sector_time_current_self",
        )?;
        sector_times_previous[s] = ensure_finite(
            raw.sector_time_previous_self[s],
            "sector_time_previous_self",
        )?;
        let bs = raw.sector_time_best_self[s];
        sector_times_best_self[s] = if bs.is_finite() && bs > 0.5 { bs } else { 0.0 };
    }

    if !is_waiting_or_menu {
        if track_length_m <= 0.0 {
            return Err(ValidationError::InvalidTrackLength(track_length_m));
        }
        if lap_distance_raw < 0.0 {
            return Err(ValidationError::NegativeLapDistance(lap_distance_raw));
        }
    }

    let lap_distance_m = if track_length_m > 0.0 {
        lap_distance_raw.clamp(0.0, track_length_m)
    } else {
        0.0
    };

    let lap_valid_state = { raw.lap_valid_state };
    let current_lap_valid = ({ raw.current_lap_valid } != 0)
        && lap_valid_state != 1
        && lap_valid_state != 2;
    let black_flag = { raw.flags.black } == 1;
    let flag_yellow = { raw.flags.yellow } == 1;
    let closest_y_raw = { raw.flags.closest_yellow_distance_into_track };
    let closest_yellow_distance_m =
        (closest_y_raw.is_finite() && closest_y_raw >= 0.0).then_some(closest_y_raw);
    let track_sector = { raw.track_sector }.clamp(0, 3);
    let flag_blue = { raw.flags.blue } == 1;
    let flag_white = { raw.flags.white } == 1;
    let flag_checkered = { raw.flags.checkered } == 1;
    let flag_black_and_white = { raw.flags.black_and_white } == 1;
    let flag_green = { raw.flags.green } == 1;
    let cut_track_warnings = { raw.cut_track_warnings }.max(0);
    let incident_points = { raw.incident_points }.max(0);

    Ok(ValidatedFrame {
        version_major,
        version_minor,
        game_paused,
        game_in_menus: game_in_menus || game_player_in_garage,
        in_pitlane,
        session_type,
        session_phase,
        session_length_format,
        number_of_laps,
        race_session_laps,
        race_session_minutes,
        session_time_remaining_sec,
        position,
        track_id,
        layout_id,
        track_name: decode_c_utf8(&raw.track_name),
        layout_name: decode_c_utf8(&raw.layout_name),
        track_length_m,
        lap_distance_fraction: if track_length_m > 0.0 {
            (lap_distance_m / track_length_m).clamp(0.0, 1.0)
        } else {
            0.0
        },
        ambient_temp_c: None,
        track_temp_c: None,
        car_id: { raw.vehicle_info.model_id },
        car_name: decode_c_utf8(&raw.vehicle_info.name),
        player_name: decode_c_utf8(&raw.player_name),
        completed_laps: { raw.completed_laps },
        lap_distance_m,
        lap_time_current_sec: lap_time_current_sec.max(0.0),
        lap_time_best_sec: if lap_time_best_sec > 0.0 {
            lap_time_best_sec
        } else {
            0.0
        },
        lap_time_previous_sec: if lap_time_previous_sec > 0.0 {
            lap_time_previous_sec
        } else {
            0.0
        },
        sector_times_current,
        sector_times_previous,
        sector_times_best_self,
        track_sector,
        current_lap_valid,
        cut_track_warnings,
        incident_points,
        black_flag,
        flag_yellow,
        closest_yellow_distance_m,
        flag_blue,
        flag_white,
        flag_checkered,
        flag_black_and_white,
        flag_green,
        speed_kmh: car_speed.max(0.0) * 3.6,
        rpm: engine_rps.max(0.0) * (60.0 / TAU),
        max_rpm: max_engine_rps.max(0.0) * (60.0 / TAU),
        upshift_rpm: upshift_rps.max(0.0) * (60.0 / TAU),
        gear: { raw.gear },
        throttle_pct: throttle_raw.clamp(0.0, 1.0) * 100.0,
        brake_pct: brake_raw.clamp(0.0, 1.0) * 100.0,
        clutch_pct: clutch_raw.clamp(0.0, 1.0) * 100.0,
        steer_norm: steer_input_raw.clamp(-1.0, 1.0),
        steer_wheel_range_deg: {
            let range = { raw.steer_wheel_range_degrees };
            let max_rot = { raw.steer_wheel_max_rotation };
            if range > 0 {
                range
            } else if max_rot > 0 {
                max_rot
            } else {
                540
            }
        },
        steer_angle_deg: {
            let range = { raw.steer_wheel_range_degrees };
            let max_rot = { raw.steer_wheel_max_rotation };
            let effective = if range > 0 {
                range
            } else if max_rot > 0 {
                max_rot
            } else {
                540
            };
            steer_input_raw.clamp(-1.0, 1.0) * (effective as f32 * 0.5)
        },
        tc_active: { raw.aid_settings.tc } == 5,
        abs_active: { raw.aid_settings.abs } == 5,
        tc_setting: { raw.traction_control_setting },
        abs_setting: { raw.abs_setting },
        time_delta_best_self_sec,
        g_lat: acc_x / GRAVITY_MS2,
        g_lon: -acc_z / GRAVITY_MS2,
        fuel_left_l: fuel_left_raw.max(0.0),
        fuel_capacity_l: fuel_capacity_raw.max(0.0),
        sim_fuel_per_lap_l,
        lap_time_best_leader_sec,
        tyre_temp_zones_c,
        tyre_temp_avg_c,
        tyre_pressure_kpa,
        tyre_wear_pct,
        tyre_grip,
        tyre_dirt,
        tyre_flatspot,
        tyre_on_mtrl,
        tyre_speed_ms,
        tyre_load_n,
        brake_temp_c,
        damage_engine_integrity,
        damage_transmission_integrity,
        damage_aero_integrity,
        damage_suspension_integrity,
        current_downforce_n,
        front_wing_height_mm,
        ride_height_mm,
        suspension_deflection_mm,
        camber_deg,
    })
}

/// Classifies longitudinal distance transitions between consecutive validated frames.
///
/// Implements Section 4.2 (> 200 m corrupt jump rejection), Section 4.4 (finish-line
/// crossing), and Section 11.2 (teleport/reset to pits detection).
pub fn classify_distance_transition(
    prev: &ValidatedFrame,
    curr: &ValidatedFrame,
) -> DistanceTransition {
    let track_len = curr.track_length_m;
    let is_finish_crossing = curr.completed_laps == prev.completed_laps + 1
        && prev.lap_distance_m > track_len * 0.95
        && curr.lap_distance_m < track_len * 0.05;

    if is_finish_crossing {
        return DistanceTransition::FinishLineCrossing;
    }

    let delta = curr.lap_distance_m - prev.lap_distance_m;
    if delta < TELEPORT_RESET_THRESHOLD_M {
        return DistanceTransition::TeleportOrReset;
    }

    if delta.abs() > MAX_SINGLE_FRAME_JUMP_M {
        return DistanceTransition::CorruptDistanceJump;
    }

    DistanceTransition::NormalAdvance
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::telemetry::r3e_binding::{encode_c_utf8, R3E_VERSION_MAJOR};

    fn make_valid_raw() -> R3eShared {
        let mut raw = R3eShared::zeroed();
        raw.version_major = R3E_VERSION_MAJOR;
        raw.version_minor = 6;
        raw.track_id = 1675;
        raw.layout_id = 2510;
        raw.track_name = encode_c_utf8("Nürburgring Grand Prix");
        raw.layout_name = encode_c_utf8("Sprint");
        raw.layout_length = 3629.0;
        raw.vehicle_info.model_id = 4201;
        raw.vehicle_info.name = encode_c_utf8("Porsche 911 GT3 R (992)");
        raw.car_speed = 50.0; // 180 km/h
        raw.engine_rps = TAU * 100.0; // 6000 RPM
        raw.upshift_rps = TAU * 130.0; // 7800 RPM
        raw.gear = 4;
        raw.throttle_raw = 0.85;
        raw.brake_raw = 0.0;
        raw.clutch_raw = 0.0;
        raw.steer_input_raw = -0.25;
        raw.local_acceleration = crate::core::telemetry::r3e_binding::R3eVec3F32 {
            x: 9.80665,
            y: 0.0,
            z: -4.903325,
        };
        raw.fuel_left = 42.5;
        raw.fuel_capacity = 100.0;
        raw.current_lap_valid = 1;
        raw.lap_distance = 1200.0;
        for i in 0..4 {
            raw.tire_temp[i].current_temp = [88.0, 90.0, 86.0];
            raw.tire_pressure[i] = 185.0;
            raw.tire_wear[i] = 0.96;
            raw.brake_temp[i].current_temp = 450.0;
        }
        raw.car_damage.engine = 1.0;
        raw.car_damage.transmission = 1.0;
        raw.car_damage.aerodynamics = 1.0;
        raw.car_damage.suspension = 1.0;
        raw
    }

    #[test]
    fn validates_and_converts_units_accurately() {
        let raw = make_valid_raw();
        let frame = validate_raw_frame(&raw).unwrap();
        assert!((frame.speed_kmh - 180.0).abs() < 1e-3);
        assert!((frame.rpm - 6000.0).abs() < 1e-1);
        assert!((frame.upshift_rpm - 7800.0).abs() < 1e-1);
        assert!((frame.throttle_pct - 85.0).abs() < 1e-3);
        assert!((frame.g_lat - 1.0).abs() < 1e-4);
        assert!((frame.g_lon - 0.5).abs() < 1e-4);
        assert!((frame.tyre_temp_avg_c[0] - 88.0).abs() < 1e-3);
        assert!((frame.tyre_wear_pct[0] - 96.0).abs() < 1e-3);
        // Default steer range fallback is 540°, -0.25 => -67.5°
        assert_eq!(frame.steer_wheel_range_deg, 540);
        assert!((frame.steer_angle_deg - (-67.5)).abs() < 1e-3);
        assert!(!frame.tc_active);
        assert!(!frame.abs_active);
    }

    #[test]
    fn maps_phase2_rpm_steering_and_aid_intervention_flags() {
        let mut raw = make_valid_raw();
        raw.max_engine_rps = TAU * 140.0; // 8400 RPM
        raw.steer_wheel_range_degrees = 480;
        raw.steer_input_raw = 0.5;
        raw.aid_settings.tc = 5;
        raw.aid_settings.abs = 5;
        raw.traction_control_setting = 4;
        raw.abs_setting = 2;
        raw.time_delta_best_self = -0.34;
        raw.tire_temp[0].current_temp = [94.0, 90.0, 86.0];

        let frame = validate_raw_frame(&raw).unwrap();
        assert!((frame.max_rpm - 8400.0).abs() < 1e-1);
        assert_eq!(frame.steer_wheel_range_deg, 480);
        assert!((frame.steer_angle_deg - 120.0).abs() < 1e-3);
        assert!(frame.tc_active);
        assert!(frame.abs_active);
        assert_eq!(frame.tc_setting, 4);
        assert_eq!(frame.abs_setting, 2);
        assert!((frame.time_delta_best_self_sec.unwrap() - (-0.34)).abs() < 1e-4);
        assert_eq!(frame.tyre_temp_zones_c[0], [94.0, 90.0, 86.0]);
    }

    #[test]
    fn extracts_sim_fuel_and_leader_pace_with_sentinel_handling() {
        let mut raw = make_valid_raw();
        raw.fuel_per_lap = -1.0;
        raw.lap_time_best_leader = -1.0;
        raw.lap_time_best_leader_class = -1.0;
        let frame = validate_raw_frame(&raw).unwrap();
        assert_eq!(frame.sim_fuel_per_lap_l, None);
        assert_eq!(frame.lap_time_best_leader_sec, None);

        raw.fuel_per_lap = 2.84;
        raw.lap_time_best_leader = 88.5;
        raw.lap_time_best_leader_class = 91.2;
        let frame2 = validate_raw_frame(&raw).unwrap();
        assert!((frame2.sim_fuel_per_lap_l.unwrap() - 2.84).abs() < 1e-4);
        assert!((frame2.lap_time_best_leader_sec.unwrap() - 91.2).abs() < 1e-4);

        raw.lap_time_best_leader_class = -1.0;
        raw.fuel_per_lap = f32::NAN;
        let frame3 = validate_raw_frame(&raw).unwrap();
        assert_eq!(frame3.sim_fuel_per_lap_l, None);
        assert!((frame3.lap_time_best_leader_sec.unwrap() - 88.5).abs() < 1e-4);
    }

    #[test]
    fn extracts_damage_integrity_downforce_and_suspension_geometry() {
        let mut raw = make_valid_raw();
        raw.car_damage.aerodynamics = 0.78;
        raw.car_damage.suspension = 0.85;
        raw.car_damage.engine = -1.0;
        raw.car_damage.transmission = 1.0;
        raw.player.current_downforce = 2450.0;
        raw.player.front_wing_height = 0.052;
        raw.player.ride_height = [0.055, 0.054, 0.066, 0.065];
        raw.player.suspension_deflection = [0.018, 0.017, 0.020, 0.019];
        raw.player.camber = [-0.05235988, -0.05235988, -0.034906585, -1.0];

        let frame = validate_raw_frame(&raw).unwrap();
        assert!((frame.damage_aero_integrity.unwrap() - 0.78).abs() < 1e-4);
        assert!((frame.damage_suspension_integrity.unwrap() - 0.85).abs() < 1e-4);
        assert_eq!(frame.damage_engine_integrity, None);
        assert!((frame.damage_transmission_integrity.unwrap() - 1.0).abs() < 1e-4);
        assert!((frame.current_downforce_n.unwrap() - 2450.0).abs() < 1e-2);
        assert!((frame.front_wing_height_mm.unwrap() - 52.0).abs() < 1e-2);
        assert!((frame.ride_height_mm[0].unwrap() - 55.0).abs() < 1e-2);
        assert!((frame.suspension_deflection_mm[0].unwrap() - 18.0).abs() < 1e-2);
        assert!((frame.camber_deg[0].unwrap() - (-3.0)).abs() < 1e-2);
        assert_eq!(frame.camber_deg[3], None);
    }

    #[test]
    fn rejects_unsupported_version() {
        let mut raw = make_valid_raw();
        raw.version_major = 1;
        assert_eq!(
            validate_raw_frame(&raw).unwrap_err(),
            ValidationError::UnsupportedVersion(1)
        );
    }

    #[test]
    fn rejects_nan_and_infinity_across_critical_fields() {
        let mut raw = make_valid_raw();
        raw.car_speed = f32::NAN;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("car_speed"))
        ));

        let mut raw = make_valid_raw();
        raw.lap_distance = f32::INFINITY;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("lap_distance"))
        ));

        let mut raw = make_valid_raw();
        raw.engine_rps = f32::NEG_INFINITY;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("engine_rps"))
        ));

        let mut raw = make_valid_raw();
        raw.tire_temp[2].current_temp[1] = f32::NAN;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("tire_temp.current_temp"))
        ));

        let mut raw = make_valid_raw();
        raw.tire_wear[0] = f32::INFINITY;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("tire_wear"))
        ));

        let mut raw = make_valid_raw();
        raw.brake_temp[3].current_temp = f32::NAN;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("brake_temp.current_temp"))
        ));

        let mut raw = make_valid_raw();
        raw.throttle_raw = f32::NAN;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("throttle_raw"))
        ));

        let mut raw = make_valid_raw();
        raw.local_acceleration.x = f32::INFINITY;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NonFiniteValue("local_acceleration.x"))
        ));
    }

    #[test]
    fn rejects_invalid_track_length_and_negative_distance() {
        let mut raw = make_valid_raw();
        raw.layout_length = 0.0;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::InvalidTrackLength(_))
        ));

        let mut raw = make_valid_raw();
        raw.lap_distance = -5.0;
        assert!(matches!(
            validate_raw_frame(&raw),
            Err(ValidationError::NegativeLapDistance(_))
        ));
    }

    #[test]
    fn classifies_distance_transitions_correctly() {
        let mut prev = validate_raw_frame(&make_valid_raw()).unwrap();
        let mut curr = prev.clone();

        // Normal advance
        prev.lap_distance_m = 1200.0;
        curr.lap_distance_m = 1201.0;
        assert_eq!(
            classify_distance_transition(&prev, &curr),
            DistanceTransition::NormalAdvance
        );

        // Corrupt spike > 200 m
        curr.lap_distance_m = 1500.0;
        assert_eq!(
            classify_distance_transition(&prev, &curr),
            DistanceTransition::CorruptDistanceJump
        );

        // Valid finish-line crossing
        prev.completed_laps = 2;
        prev.lap_distance_m = 3620.0; // > 95% of 3629
        curr.completed_laps = 3;
        curr.lap_distance_m = 4.0; // < 5% of 3629
        assert_eq!(
            classify_distance_transition(&prev, &curr),
            DistanceTransition::FinishLineCrossing
        );

        // Teleport to pits (< -300 m without lap increment)
        prev.completed_laps = 2;
        prev.lap_distance_m = 2100.0;
        curr.completed_laps = 2;
        curr.lap_distance_m = 120.0;
        assert_eq!(
            classify_distance_transition(&prev, &curr),
            DistanceTransition::TeleportOrReset
        );
    }
}
