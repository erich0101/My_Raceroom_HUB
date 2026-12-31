//! Exact binary-compatible Rust bindings for RaceRoom Racing Experience `$R3E` shared memory.
//!
//! Matches `kwstudios-sweden/r3e-api` `sample-c/src/r3e.h` v3.6 (`#pragma pack(push, 1)`).
//! All structs use `#[repr(C, packed(1))]`; always copy fields out by value before taking
//! references or formatting to avoid Rust error `E0793`.

#![allow(non_camel_case_types, dead_code)]

pub const R3E_SHARED_MEMORY_NAME: &str = "$R3E";
pub const R3E_VERSION_MAJOR: i32 = 3;
pub const R3E_VERSION_MINOR: i32 = 6;
pub const R3E_MIN_SUPPORTED_VERSION_MAJOR: i32 = 2;

pub const R3E_NUM_DRIVERS_MAX: usize = 128;
pub const R3E_TIRE_INDEX_MAX: usize = 4;
pub const R3E_TIRE_TEMP_INDEX_MAX: usize = 3;
pub const R3E_PIT_MENU_MAX: usize = 12;

pub const R3E_TIRE_FRONT_LEFT: usize = 0;
pub const R3E_TIRE_FRONT_RIGHT: usize = 1;
pub const R3E_TIRE_REAR_LEFT: usize = 2;
pub const R3E_TIRE_REAR_RIGHT: usize = 3;

pub const R3E_TIRE_TEMP_LEFT: usize = 0;
pub const R3E_TIRE_TEMP_CENTER: usize = 1;
pub const R3E_TIRE_TEMP_RIGHT: usize = 2;

pub const R3E_SESSION_UNAVAILABLE: i32 = -1;
pub const R3E_SESSION_PRACTICE: i32 = 0;
pub const R3E_SESSION_QUALIFY: i32 = 1;
pub const R3E_SESSION_RACE: i32 = 2;
pub const R3E_SESSION_WARMUP: i32 = 3;

pub const R3E_SESSION_PHASE_UNAVAILABLE: i32 = -1;
pub const R3E_SESSION_PHASE_GARAGE: i32 = 1;
pub const R3E_SESSION_PHASE_GRIDWALK: i32 = 2;
pub const R3E_SESSION_PHASE_FORMATION: i32 = 3;
pub const R3E_SESSION_PHASE_COUNTDOWN: i32 = 4;
pub const R3E_SESSION_PHASE_GREEN: i32 = 5;
pub const R3E_SESSION_PHASE_CHECKERED: i32 = 6;

pub const R3E_CONTROL_PLAYER: i32 = 0;

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eVec3F32 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eVec3F64 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eOriF32 {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eSectorStarts {
    pub sector1: f32,
    pub sector2: f32,
    pub sector3: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3ePlayerData {
    pub user_id: i32,
    pub game_simulation_ticks: i32,
    pub game_simulation_time: f64,
    pub position: R3eVec3F64,
    pub velocity: R3eVec3F64,
    pub local_velocity: R3eVec3F64,
    pub acceleration: R3eVec3F64,
    pub local_acceleration: R3eVec3F64,
    pub orientation: R3eVec3F64,
    pub rotation: R3eVec3F64,
    pub angular_acceleration: R3eVec3F64,
    pub angular_velocity: R3eVec3F64,
    pub local_angular_velocity: R3eVec3F64,
    pub local_g_force: R3eVec3F64,
    pub steering_force: f64,
    pub steering_force_percentage: f64,
    pub engine_torque: f64,
    pub current_downforce: f64,
    pub voltage: f64,
    pub ers_level: f64,
    pub power_mgu_h: f64,
    pub power_mgu_k: f64,
    pub torque_mgu_k: f64,
    pub suspension_deflection: [f64; R3E_TIRE_INDEX_MAX],
    pub suspension_velocity: [f64; R3E_TIRE_INDEX_MAX],
    pub camber: [f64; R3E_TIRE_INDEX_MAX],
    pub ride_height: [f64; R3E_TIRE_INDEX_MAX],
    pub front_wing_height: f64,
    pub front_roll_angle: f64,
    pub rear_roll_angle: f64,
    pub third_spring_suspension_deflection_front: f64,
    pub third_spring_suspension_velocity_front: f64,
    pub third_spring_suspension_deflection_rear: f64,
    pub third_spring_suspension_velocity_rear: f64,
    pub unused1: f64,
    pub unused2: f64,
    pub unused3: f64,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eFlags {
    pub yellow: i32,
    pub yellow_caused_it: i32,
    pub yellow_overtake: i32,
    pub yellow_positions_gained: i32,
    pub sector_yellow: [i32; 3],
    pub closest_yellow_distance_into_track: f32,
    pub blue: i32,
    pub black: i32,
    pub green: i32,
    pub checkered: i32,
    pub white: i32,
    pub black_and_white: i32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eCarDamage {
    pub engine: f32,
    pub transmission: f32,
    pub aerodynamics: f32,
    pub suspension: f32,
    pub unused1: f32,
    pub unused2: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eCutTrackPenalties {
    pub drive_through: f32,
    pub stop_and_go: f32,
    pub pit_stop: f32,
    pub time_deduction: f32,
    pub slow_down: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eDrs {
    pub equipped: i32,
    pub available: i32,
    pub num_activations_left: i32,
    pub engaged: i32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3ePushToPass {
    pub available: i32,
    pub engaged: i32,
    pub amount_left: i32,
    pub engaged_time_left: f32,
    pub wait_time_left: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eTireTemp {
    pub current_temp: [f32; R3E_TIRE_TEMP_INDEX_MAX],
    pub optimal_temp: f32,
    pub cold_temp: f32,
    pub hot_temp: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eBrakeTemp {
    pub current_temp: f32,
    pub optimal_temp: f32,
    pub cold_temp: f32,
    pub hot_temp: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eAidSettings {
    pub abs: i32,
    pub tc: i32,
    pub esp: i32,
    pub countersteer: i32,
    pub cornering: i32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eDriverInfo {
    pub name: [u8; 64],
    pub car_number: i32,
    pub class_id: i32,
    pub model_id: i32,
    pub team_id: i32,
    pub livery_id: i32,
    pub manufacturer_id: i32,
    pub user_id: i32,
    pub slot_id: i32,
    pub class_performance_index: i32,
    pub engine_type: i32,
    pub car_width: f32,
    pub car_length: f32,
    pub rating: f32,
    pub reputation: f32,
    pub unused1: f32,
    pub unused2: f32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eDriverData {
    pub driver_info: R3eDriverInfo,
    pub finish_status: i32,
    pub place: i32,
    pub place_class: i32,
    pub lap_distance: f32,
    pub lap_distance_fraction: f32,
    pub position: R3eVec3F32,
    pub track_sector: i32,
    pub completed_laps: i32,
    pub current_lap_valid: i32,
    pub lap_time_current_self: f32,
    pub sector_time_current_self: [f32; 3],
    pub sector_time_previous_self: [f32; 3],
    pub sector_time_best_self: [f32; 3],
    pub time_delta_front: f32,
    pub time_delta_behind: f32,
    pub pitstop_status: i32,
    pub in_pitlane: i32,
    pub num_pitstops: i32,
    pub penalties: R3eCutTrackPenalties,
    pub car_speed: f32,
    pub tire_type_front: i32,
    pub tire_type_rear: i32,
    pub tire_subtype_front: i32,
    pub tire_subtype_rear: i32,
    pub base_penalty_weight: f32,
    pub aid_penalty_weight: f32,
    pub drs_state: i32,
    pub ptp_state: i32,
    pub virtual_energy: f32,
    pub penalty_type: i32,
    pub penalty_reason: i32,
    pub engine_state: i32,
    pub orientation: R3eVec3F32,
    pub start_group: i32,
    pub start_phase: i32,
    pub formation_slot: i32,
}

#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct R3eShared {
    // Version
    pub version_major: i32,
    pub version_minor: i32,
    pub all_drivers_offset: i32,
    pub driver_data_size: i32,

    // Game State
    pub game_mode: i32,
    pub game_paused: i32,
    pub game_in_menus: i32,
    pub game_in_replay: i32,
    pub game_using_vr: i32,
    pub game_player_in_garage: i32,

    // High detail player data
    pub player: R3ePlayerData,

    // Event and session
    pub track_name: [u8; 64],
    pub layout_name: [u8; 64],
    pub track_id: i32,
    pub layout_id: i32,
    pub layout_length: f32,
    pub sector_start_factors: R3eSectorStarts,
    pub race_session_laps: [i32; 3],
    pub race_session_minutes: [i32; 3],
    pub event_index: i32,
    pub session_type: i32,
    pub session_iteration: i32,
    pub session_length_format: i32,
    pub session_pit_speed_limit: f32,
    pub session_phase: i32,
    pub start_lights: i32,
    pub tire_wear_active: i32,
    pub fuel_use_active: i32,
    pub number_of_laps: i32,
    pub session_time_duration: f32,
    pub session_time_remaining: f32,
    pub max_incident_points: i32,
    pub start_mode: i32,
    pub start_group_count: i32,

    // Pit
    pub pit_window_status: i32,
    pub pit_window_start: i32,
    pub pit_window_end: i32,
    pub in_pitlane: i32,
    pub pit_menu_selection: i32,
    pub pit_menu_state: [i32; R3E_PIT_MENU_MAX],
    pub pit_state: i32,
    pub pit_total_duration: f32,
    pub pit_elapsed_time: f32,
    pub pit_action: i32,
    pub num_pitstops: i32,
    pub pit_min_duration_total: f32,
    pub pit_min_duration_left: f32,

    // Scoring & Timings
    pub flags: R3eFlags,
    pub position: i32,
    pub position_class: i32,
    pub finish_status: i32,
    pub cut_track_warnings: i32,
    pub penalties: R3eCutTrackPenalties,
    pub num_penalties: i32,
    pub completed_laps: i32,
    pub current_lap_valid: i32,
    pub track_sector: i32,
    pub lap_distance: f32,
    pub lap_distance_fraction: f32,
    pub lap_time_best_leader: f32,
    pub lap_time_best_leader_class: f32,
    pub session_best_lap_sector_times: [f32; 3],
    pub lap_time_best_self: f32,
    pub sector_time_best_self: [f32; 3],
    pub lap_time_previous_self: f32,
    pub sector_time_previous_self: [f32; 3],
    pub lap_time_current_self: f32,
    pub sector_time_current_self: [f32; 3],
    pub lap_time_delta_leader: f32,
    pub lap_time_delta_leader_class: f32,
    pub time_delta_front: f32,
    pub time_delta_behind: f32,
    pub time_delta_best_self: f32,
    pub best_individual_sector_time_self: [f32; 3],
    pub best_individual_sector_time_leader: [f32; 3],
    pub best_individual_sector_time_leader_class: [f32; 3],
    pub incident_points: i32,
    pub lap_valid_state: i32,
    pub prev_lap_valid: i32,
    pub discharge_rate: f32,
    pub brake_regen: f32,
    pub unused1: f32,

    // Vehicle information
    pub vehicle_info: R3eDriverInfo,
    pub player_name: [u8; 64],

    // Vehicle state
    pub control_type: i32,
    pub car_speed: f32,
    pub engine_rps: f32,
    pub max_engine_rps: f32,
    pub upshift_rps: f32,
    pub gear: i32,
    pub num_gears: i32,
    pub car_cg_location: R3eVec3F32,
    pub car_orientation: R3eOriF32,
    pub local_acceleration: R3eVec3F32,
    pub total_mass: f32,
    pub fuel_left: f32,
    pub fuel_capacity: f32,
    pub fuel_per_lap: f32,
    pub virtual_energy_left: f32,
    pub virtual_energy_capacity: f32,
    pub virtual_energy_per_lap: f32,
    pub engine_temp: f32,
    pub engine_oil_temp: f32,
    pub fuel_pressure: f32,
    pub engine_oil_pressure: f32,
    pub turbo_pressure: f32,
    pub throttle: f32,
    pub throttle_raw: f32,
    pub brake: f32,
    pub brake_raw: f32,
    pub clutch: f32,
    pub clutch_raw: f32,
    pub steer_input_raw: f32,
    pub steer_lock_degrees: i32,
    pub steer_wheel_range_degrees: i32,
    pub aid_settings: R3eAidSettings,
    pub drs: R3eDrs,
    pub pit_limiter: i32,
    pub push_to_pass: R3ePushToPass,
    pub brake_bias: f32,
    pub drs_num_activations_total: i32,
    pub ptp_num_activations_total: i32,
    pub battery_soc: f32,
    pub water_left: f32,
    pub abs_setting: i32,
    pub headlights: i32,
    pub steer_wheel_max_rotation: i32,

    // Tires
    pub tire_type: i32,
    pub tire_rps: [f32; R3E_TIRE_INDEX_MAX],
    pub tire_speed: [f32; R3E_TIRE_INDEX_MAX],
    pub tire_grip: [f32; R3E_TIRE_INDEX_MAX],
    pub tire_wear: [f32; R3E_TIRE_INDEX_MAX],
    pub tire_flatspot: [i32; R3E_TIRE_INDEX_MAX],
    pub tire_pressure: [f32; R3E_TIRE_INDEX_MAX],
    pub tire_dirt: [f32; R3E_TIRE_INDEX_MAX],
    pub tire_temp: [R3eTireTemp; R3E_TIRE_INDEX_MAX],
    pub tire_type_front: i32,
    pub tire_type_rear: i32,
    pub tire_subtype_front: i32,
    pub tire_subtype_rear: i32,
    pub brake_temp: [R3eBrakeTemp; R3E_TIRE_INDEX_MAX],
    pub brake_pressure: [f32; R3E_TIRE_INDEX_MAX],

    // Electronics
    pub traction_control_setting: i32,
    pub engine_map_setting: i32,
    pub engine_brake_setting: i32,
    pub traction_control_percent: f32,
    pub tire_on_mtrl: [i32; R3E_TIRE_INDEX_MAX],
    pub tire_load: [f32; R3E_TIRE_INDEX_MAX],

    // Damage
    pub car_damage: R3eCarDamage,

    // Driver info
    pub num_cars: i32,
    pub all_drivers_data_1: [R3eDriverData; R3E_NUM_DRIVERS_MAX],

    // Start procedure (added in v3.6)
    pub formation_speed_limit: f32,
    pub formation_pace_floor: f32,
    pub start_corridor_lap_distance: f32,
    pub formation_side: i32,
    pub formation_follow_slot_id: i32,
    pub pitlane_start_delay_remaining: f32,
    pub start_penalty_pending: i32,
}

impl R3eShared {
    /// Returns a zero-initialized instance. All fields are POD integers/floats/arrays.
    pub fn zeroed() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

/// Decodes a NUL-terminated UTF-8 fixed-size byte buffer from `$R3E`.
pub fn decode_c_utf8(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

/// Encodes a Rust string into a fixed-size NUL-padded UTF-8 byte buffer.
pub fn encode_c_utf8<const N: usize>(value: &str) -> [u8; N] {
    let mut buf = [0u8; N];
    let bytes = value.as_bytes();
    let copy_len = bytes.len().min(N.saturating_sub(1));
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn packed_sizes_and_offsets_match_spec() {
        assert_eq!(size_of::<R3eVec3F32>(), 12);
        assert_eq!(size_of::<R3eVec3F64>(), 24);
        assert_eq!(size_of::<R3eOriF32>(), 12);
        assert_eq!(size_of::<R3eSectorStarts>(), 12);
        assert_eq!(size_of::<R3eTireTemp>(), 24);
        assert_eq!(size_of::<R3eBrakeTemp>(), 16);
        assert_eq!(size_of::<R3eFlags>(), 56);
        assert_eq!(size_of::<R3eDriverInfo>(), 128);
        assert_eq!(size_of::<R3eDriverData>(), 328);

        let num_cars_offset = offset_of!(R3eShared, num_cars);
        let drivers_offset = offset_of!(R3eShared, all_drivers_data_1);
        assert_eq!(drivers_offset - num_cars_offset, size_of::<i32>());
        assert!(
            num_cars_offset > 1500 && num_cars_offset < 2500,
            "unexpected num_cars offset: {num_cars_offset}"
        );

        // Start procedure tail (7 fields * 4 bytes = 28 bytes)
        let tail_start = offset_of!(R3eShared, formation_speed_limit);
        assert_eq!(size_of::<R3eShared>() - tail_start, 28);
    }

    #[test]
    fn utf8_roundtrip_and_truncation() {
        let encoded: [u8; 64] = encode_c_utf8("Nürburgring Grand Prix");
        assert_eq!(decode_c_utf8(&encoded), "Nürburgring Grand Prix");

        let tiny: [u8; 8] = encode_c_utf8("ABCDEFGHIJKLM");
        assert_eq!(tiny[7], 0);
        assert_eq!(decode_c_utf8(&tiny), "ABCDEFG");
    }
}
