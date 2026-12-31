//! Deterministic 60 Hz simulated RaceRoom `$R3E` telemetry generator.
//!
//! Produces realistic GT3 physics across Nürburgring Grand Prix (Sprint, 3629 m) and supports
//! fault injection (`NaN`, `Infinity`, corrupt distance jump, cut-track, teleport, pause)
//! plus a real Win32 shared memory runner thread.

use std::f32::consts::TAU;
use std::mem::{offset_of, size_of};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::r3e_binding::{
    encode_c_utf8, R3eDriverData, R3eOriF32, R3eShared, R3eVec3F32, R3E_CONTROL_PLAYER,
    R3E_SESSION_PHASE_GREEN, R3E_SESSION_PRACTICE, R3E_VERSION_MAJOR, R3E_VERSION_MINOR,
};
use super::shared_memory::{mapping_exists, SharedMemoryError, SharedMemoryWriter};

pub const MOCK_TRACK_ID: i32 = 1675;
pub const MOCK_LAYOUT_ID: i32 = 2510;
pub const MOCK_TRACK_NAME: &str = "Nürburgring Grand Prix";
pub const MOCK_LAYOUT_NAME: &str = "Sprint";
pub const MOCK_TRACK_LENGTH_M: f32 = 3629.0;
pub const MOCK_CAR_ID: i32 = 4201;
pub const MOCK_CAR_NAME: &str = "Porsche 911 GT3 R (992)";
pub const MOCK_HZ: f32 = 60.0;
pub const MOCK_DT_SEC: f32 = 1.0 / MOCK_HZ;

#[derive(Debug, Clone)]
pub struct MockProfile {
    pub track_id: i32,
    pub layout_id: i32,
    pub track_name: String,
    pub layout_name: String,
    pub track_length_m: f32,
    pub car_id: i32,
    pub car_name: String,
}

impl Default for MockProfile {
    fn default() -> Self {
        Self {
            track_id: MOCK_TRACK_ID,
            layout_id: MOCK_LAYOUT_ID,
            track_name: MOCK_TRACK_NAME.to_string(),
            layout_name: MOCK_LAYOUT_NAME.to_string(),
            track_length_m: MOCK_TRACK_LENGTH_M,
            car_id: MOCK_CAR_ID,
            car_name: MOCK_CAR_NAME.to_string(),
        }
    }
}

enum PendingFault {
    NanSpeed,
    InfDistance,
    CorruptJump(f32),
}

/// Stateful 60 Hz vehicle & track simulation emitting exact `R3eShared` structs.
pub struct MockTelemetryGenerator {
    profile: MockProfile,
    sim_time_sec: f32,
    lap_time_sec: f32,
    lap_time_prev_sec: f32,
    lap_time_best_sec: f32,
    sector_times_curr: [f32; 3],
    sector_times_prev: [f32; 3],
    sector_start_time_sec: f32,
    current_sector: usize,
    completed_laps: i32,
    lap_distance_m: f32,
    speed_ms: f32,
    fuel_left_l: f32,
    fuel_capacity_l: f32,
    tyre_wear: [f32; 4],
    tyre_temp_c: [f32; 4],
    brake_temp_c: [f32; 4],
    aero_integrity: f32,
    susp_integrity: f32,
    engine_integrity: f32,
    trans_integrity: f32,
    paused: bool,
    current_lap_valid: bool,
    cut_track_warnings: i32,
    in_pitlane: bool,
    pending_fault: Option<PendingFault>,
}

impl MockTelemetryGenerator {
    pub fn new(profile: MockProfile) -> Self {
        Self {
            profile,
            sim_time_sec: 0.0,
            lap_time_sec: 0.0,
            lap_time_prev_sec: -1.0,
            lap_time_best_sec: -1.0,
            sector_times_curr: [-1.0; 3],
            sector_times_prev: [-1.0; 3],
            sector_start_time_sec: 0.0,
            current_sector: 0,
            completed_laps: 0,
            lap_distance_m: 0.0,
            speed_ms: 48.0, // rolling start across S/F line (~173 km/h)
            fuel_left_l: 60.0,
            fuel_capacity_l: 100.0,
            tyre_wear: [1.0; 4],
            tyre_temp_c: [82.0, 81.0, 79.0, 78.5],
            brake_temp_c: [320.0, 320.0, 290.0, 290.0],
            aero_integrity: 1.0,
            susp_integrity: 1.0,
            engine_integrity: 1.0,
            trans_integrity: 1.0,
            paused: false,
            current_lap_valid: true,
            cut_track_warnings: 0,
            in_pitlane: false,
            pending_fault: None,
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn set_in_pitlane(&mut self, in_pitlane: bool) {
        self.in_pitlane = in_pitlane;
    }

    pub fn trigger_cut_track(&mut self) {
        self.cut_track_warnings += 1;
        self.current_lap_valid = false;
    }

    pub fn trigger_teleport_to_pits(&mut self) {
        self.lap_distance_m = 40.0;
        self.speed_ms = 22.0;
        self.in_pitlane = true;
    }

    pub fn inject_nan_frame(&mut self) {
        self.pending_fault = Some(PendingFault::NanSpeed);
    }

    pub fn inject_inf_frame(&mut self) {
        self.pending_fault = Some(PendingFault::InfDistance);
    }

    pub fn inject_corrupt_jump(&mut self, delta_m: f32) {
        self.pending_fault = Some(PendingFault::CorruptJump(delta_m));
    }

    pub fn inject_damage(
        &mut self,
        aero_integrity: f32,
        susp_integrity: f32,
        engine_integrity: f32,
        trans_integrity: f32,
    ) {
        self.aero_integrity = aero_integrity.clamp(0.0, 1.0);
        self.susp_integrity = susp_integrity.clamp(0.0, 1.0);
        self.engine_integrity = engine_integrity.clamp(0.0, 1.0);
        self.trans_integrity = trans_integrity.clamp(0.0, 1.0);
    }

    pub fn completed_laps(&self) -> i32 {
        self.completed_laps
    }

    /// Computes target speed (m/s), lateral corner direction, and braking/throttle intent
    /// as a smooth normalized function of track progress `frac` in `[0.0, 1.0)`.
    fn track_profile(frac: f32) -> (f32, f32) {
        // 6 corners around the circuit: (center_frac, half_width, min_speed_ms, steer_sign)
        const CORNERS: [(f32, f32, f32, f32); 6] = [
            (0.12, 0.045, 21.0, 1.0),  // T1 heavy braking hairpin (~76 km/h)
            (0.28, 0.055, 28.0, -1.0), // T2 medium-slow left (~101 km/h)
            (0.45, 0.040, 36.0, 1.0),  // T3 fast right (~130 km/h)
            (0.62, 0.050, 24.0, -1.0), // T4 chicane (~86 km/h)
            (0.78, 0.045, 32.0, 1.0),  // T5 sweeping right (~115 km/h)
            (0.91, 0.035, 29.0, 1.0),  // T6 final corner (~104 km/h)
        ];

        let mut target_speed = 66.5f32; // ~239 km/h straight speed
        let mut steer_dir = 0.0f32;

        for (center, width, vmin, sign) in CORNERS {
            let d = ((frac - center) / width).abs();
            if d < 1.0 {
                let weight = 0.5 * (1.0 + (std::f32::consts::PI * d).cos());
                let corner_speed = 66.5 + (vmin - 66.5) * weight;
                if corner_speed < target_speed {
                    target_speed = corner_speed;
                    steer_dir = sign * weight;
                }
            }
        }

        (target_speed, steer_dir)
    }

    fn gear_and_rpm(speed_ms: f32) -> (i32, f32, f32) {
        let kmh = speed_ms * 3.6;
        let (gear, min_kmh, max_kmh) = if kmh < 75.0 {
            (1, 0.0, 80.0)
        } else if kmh < 115.0 {
            (2, 65.0, 122.0)
        } else if kmh < 155.0 {
            (3, 102.0, 162.0)
        } else if kmh < 192.0 {
            (4, 140.0, 198.0)
        } else if kmh < 224.0 {
            (5, 178.0, 232.0)
        } else {
            (6, 208.0, 265.0)
        };

        let ratio = ((kmh - min_kmh) / (max_kmh - min_kmh)).clamp(0.0, 1.0);
        let rpm = 4400.0 + ratio * 3800.0;
        let upshift_rpm = 7950.0;
        (gear, rpm * (TAU / 60.0), upshift_rpm * (TAU / 60.0))
    }

    /// Advances the simulation by one frame (`dt_sec`) and returns a populated `R3eShared`.
    pub fn next_frame(&mut self, dt_sec: f32) -> R3eShared {
        let track_len = self.profile.track_length_m;
        let mut throttle = 0.0f32;
        let mut brake = 0.0f32;
        let mut accel_lon = 0.0f32;
        let mut accel_lat = 0.0f32;
        let mut steer = 0.0f32;

        if !self.paused {
            let frac = (self.lap_distance_m / track_len).clamp(0.0, 0.9999);
            let (target_speed, steer_dir) = Self::track_profile(frac);
            let speed_err = target_speed - self.speed_ms;

            if speed_err >= 0.5 {
                throttle = (speed_err / 10.0).clamp(0.35, 1.0);
                brake = 0.0;
                accel_lon = 5.5 * throttle; // ~0.56 G accel
            } else if speed_err <= -0.5 {
                throttle = 0.0;
                brake = (-speed_err / 12.0).clamp(0.2, 1.0);
                accel_lon = -13.5 * brake; // up to ~-1.38 G braking
            } else {
                throttle = 0.55;
                brake = 0.0;
                accel_lon = 0.0;
            }

            self.speed_ms = (self.speed_ms + accel_lon * dt_sec).clamp(15.0, 68.5);
            steer = (steer_dir * 0.65).clamp(-1.0, 1.0);
            accel_lat = steer_dir * 15.2 * (self.speed_ms / 40.0).clamp(0.4, 1.2);

            self.sim_time_sec += dt_sec;
            self.lap_time_sec += dt_sec;
            let new_dist = self.lap_distance_m + self.speed_ms * dt_sec;

            // Fuel burn (~2.84 L per 92 s lap at full pace)
            let fuel_rate_l_per_sec = 0.012 + 0.028 * throttle;
            self.fuel_left_l = (self.fuel_left_l - fuel_rate_l_per_sec * dt_sec).max(0.5);

            // Tire wear & thermal response
            let load_factor = (accel_lat.abs() / 15.0 + brake) * 0.5;
            for i in 0..4 {
                self.tyre_wear[i] = (self.tyre_wear[i] - (0.00004 + load_factor * 0.00006) * dt_sec).max(0.0);
                let target_temp = 80.0 + load_factor * 18.0 + if i < 2 { 2.5 } else { 0.0 };
                self.tyre_temp_c[i] += (target_temp - self.tyre_temp_c[i]) * (dt_sec * 0.25);

                let target_brake_temp = 290.0 + brake * 430.0 + if i < 2 { 35.0 } else { 0.0 };
                self.brake_temp_c[i] += (target_brake_temp - self.brake_temp_c[i]) * (dt_sec * 1.4);
            }

            // Sector progression (1/3, 2/3, finish)
            let new_sector = if new_dist < track_len / 3.0 {
                0
            } else if new_dist < track_len * (2.0 / 3.0) {
                1
            } else {
                2
            };

            if new_sector > self.current_sector {
                let sector_elapsed = self.lap_time_sec - self.sector_start_time_sec;
                self.sector_times_curr[self.current_sector] = sector_elapsed;
                self.sector_start_time_sec = self.lap_time_sec;
                self.current_sector = new_sector;
            }

            // Finish line crossing
            if new_dist >= track_len {
                let final_sector = self.lap_time_sec - self.sector_start_time_sec;
                self.sector_times_curr[2] = final_sector;
                self.sector_times_prev = self.sector_times_curr;
                self.sector_times_curr = [-1.0; 3];
                self.sector_start_time_sec = 0.0;
                self.current_sector = 0;

                self.lap_time_prev_sec = self.lap_time_sec;
                if self.current_lap_valid
                    && (self.lap_time_best_sec <= 0.0 || self.lap_time_sec < self.lap_time_best_sec)
                {
                    self.lap_time_best_sec = self.lap_time_sec;
                }

                self.completed_laps += 1;
                self.lap_distance_m = new_dist - track_len;
                self.lap_time_sec = 0.0;
                self.current_lap_valid = true;
                self.in_pitlane = false;
            } else {
                self.lap_distance_m = new_dist;
            }
        }

        let (gear, engine_rps, upshift_rps) = Self::gear_and_rpm(self.speed_ms);

        let mut raw = R3eShared::zeroed();
        raw.version_major = R3E_VERSION_MAJOR;
        raw.version_minor = R3E_VERSION_MINOR;
        raw.all_drivers_offset = offset_of!(R3eShared, num_cars) as i32;
        raw.driver_data_size = size_of::<R3eDriverData>() as i32;

        raw.game_paused = if self.paused { 1 } else { 0 };
        raw.game_in_menus = 0;
        raw.game_player_in_garage = 0;

        raw.player.game_simulation_time = self.sim_time_sec as f64;
        raw.track_name = encode_c_utf8(&self.profile.track_name);
        raw.layout_name = encode_c_utf8(&self.profile.layout_name);
        raw.track_id = self.profile.track_id;
        raw.layout_id = self.profile.layout_id;
        raw.layout_length = track_len;
        raw.sector_start_factors.sector1 = 0.0;
        raw.sector_start_factors.sector2 = 1.0 / 3.0;
        raw.sector_start_factors.sector3 = 2.0 / 3.0;

        raw.session_type = R3E_SESSION_PRACTICE;
        raw.session_length_format = 2; // time + 1 extra lap
        raw.race_session_minutes = [20, 0, 0];
        raw.lap_time_best_leader = 90.12;
        raw.lap_time_best_leader_class = 90.12;
        raw.session_time_duration = 1800.0;
        raw.session_time_remaining = (1800.0 - self.sim_time_sec).max(0.0);
        raw.session_phase = R3E_SESSION_PHASE_GREEN;
        raw.in_pitlane = if self.in_pitlane { 1 } else { 0 };
        raw.position = 4;

        raw.flags.green = 1;
        raw.cut_track_warnings = self.cut_track_warnings;
        raw.incident_points = self.cut_track_warnings * 2;
        raw.completed_laps = self.completed_laps;
        raw.current_lap_valid = if self.current_lap_valid { 1 } else { 0 };
        raw.track_sector = (self.current_sector + 1) as i32;
        raw.lap_distance = self.lap_distance_m;
        raw.lap_distance_fraction = (self.lap_distance_m / track_len).clamp(0.0, 1.0);
        raw.lap_time_current_self = self.lap_time_sec;
        raw.lap_time_previous_self = self.lap_time_prev_sec;
        raw.lap_time_best_self = self.lap_time_best_sec;
        raw.sector_time_current_self = self.sector_times_curr;
        raw.sector_time_previous_self = self.sector_times_prev;

        raw.vehicle_info.model_id = self.profile.car_id;
        raw.vehicle_info.name = encode_c_utf8(&self.profile.car_name);
        raw.vehicle_info.slot_id = 0;
        raw.vehicle_info.car_number = 92;
        raw.vehicle_info.class_id = 1703; // GT3
        raw.vehicle_info.car_width = 2.02;
        raw.vehicle_info.car_length = 4.63;
        raw.player_name = encode_c_utf8("Erich Mock");
        raw.control_type = R3E_CONTROL_PLAYER;

        // Closed circular track ring of exact circumference `track_len` so local radar
        // Euclidean distances match arc lengths closely (< 0.5% error within 15 m).
        let pose_on_ring = |dist_m: f32, lane_right_m: f32| -> (f32, f32, f32) {
            let radius = (track_len / TAU).max(20.0);
            let angle = (dist_m.rem_euclid(track_len) / track_len) * TAU;
            let r = radius + lane_right_m;
            let x = r * angle.sin();
            let z = r * angle.cos();
            let yaw = -(std::f32::consts::FRAC_PI_2 - angle);
            (x, z, yaw)
        };
        let (px, pz, pyaw) = pose_on_ring(self.lap_distance_m, 0.0);
        raw.car_cg_location = R3eVec3F32 { x: px, y: 0.0, z: pz };
        raw.car_orientation = R3eOriF32 {
            pitch: 0.0,
            yaw: pyaw,
            roll: 0.0,
        };

        raw.car_speed = self.speed_ms;
        raw.engine_rps = engine_rps;
        raw.max_engine_rps = 8400.0 * (TAU / 60.0);
        raw.upshift_rps = upshift_rps;
        raw.gear = gear;
        raw.num_gears = 6;
        // RaceRoom local acceleration: +X = left, +Y = up, +Z = back (so braking => +Z).
        raw.local_acceleration = R3eVec3F32 {
            x: accel_lat,
            y: 0.0,
            z: -accel_lon,
        };
        raw.fuel_left = self.fuel_left_l;
        raw.fuel_capacity = self.fuel_capacity_l;
        raw.fuel_per_lap = 2.84;

        raw.throttle = throttle;
        raw.throttle_raw = throttle;
        raw.brake = brake;
        raw.brake_raw = brake;
        raw.clutch = 0.0;
        raw.clutch_raw = 0.0;
        raw.steer_input_raw = steer;
        raw.steer_lock_degrees = 15;
        raw.steer_wheel_range_degrees = 540;
        raw.aid_settings.abs = if brake > 0.82 { 5 } else { 1 };
        raw.aid_settings.tc = if throttle > 0.88 && steer.abs() > 0.25 {
            5
        } else {
            1
        };
        raw.traction_control_setting = 3;
        raw.abs_setting = 2;
        raw.time_delta_best_self = if self.lap_time_best_sec > 0.0 {
            ((self.lap_distance_m / track_len) * 2.0 * std::f32::consts::PI).sin() * 0.35
        } else {
            -1000.0
        };

        for i in 0..4 {
            let base = self.tyre_temp_c[i];
            raw.tire_temp[i].current_temp = [base + 2.0, base, base - 1.5];
            raw.tire_temp[i].optimal_temp = 88.0;
            raw.tire_temp[i].cold_temp = 70.0;
            raw.tire_temp[i].hot_temp = 105.0;
            raw.tire_pressure[i] = 185.0;
            raw.tire_wear[i] = self.tyre_wear[i];
            let temp_opt = 1.0 - ((base - 88.0).abs() / 60.0).clamp(0.0, 0.22);
            raw.tire_grip[i] = (temp_opt * (0.88 + 0.12 * self.tyre_wear[i])).clamp(0.60, 0.99);
            // Subtle simulated dirt pickup on FR to demonstrate per-wheel diagnostics live
            raw.tire_dirt[i] = if i == 1 {
                ((self.sim_time_sec * 0.25).sin() - 0.5).max(0.0) * 0.28
            } else {
                0.0
            };
            raw.tire_flatspot[i] = 0;
            raw.tire_on_mtrl[i] = 1; // R3E_MTRL_TYPE_TARMAC
            let long_shift = if i < 2 { -accel_lon * 120.0 } else { accel_lon * 120.0 };
            let lat_shift = if i % 2 == 0 { accel_lat * 95.0 } else { -accel_lat * 95.0 };
            raw.tire_load[i] = (3600.0 + long_shift + lat_shift).max(400.0);
            let slip_factor = if brake > 0.92 && i == 0 {
                0.85 // brief FL lock under threshold braking
            } else if throttle > 0.92 && steer.abs() > 0.25 && i >= 2 {
                1.14 // brief rear spin exiting corner
            } else {
                1.0
            };
            raw.tire_speed[i] = (self.speed_ms * slip_factor).max(0.0);
            raw.brake_temp[i].current_temp = self.brake_temp_c[i];
            raw.brake_temp[i].optimal_temp = 520.0;
            raw.brake_temp[i].cold_temp = 200.0;
            raw.brake_temp[i].hot_temp = 750.0;
        }

        raw.car_damage.engine = self.engine_integrity;
        raw.car_damage.transmission = self.trans_integrity;
        raw.car_damage.aerodynamics = self.aero_integrity;
        raw.car_damage.suspension = self.susp_integrity;

        let aero_compression = (self.speed_ms / 70.0).powi(2) * 0.008;
        raw.player.current_downforce =
            (0.85 * self.aero_integrity * self.speed_ms * self.speed_ms) as f64;
        raw.player.front_wing_height = (0.055 - aero_compression * 0.6).max(0.032) as f64;
        raw.player.ride_height = [
            (0.058 - aero_compression) as f64,
            (0.058 - aero_compression) as f64,
            (0.068 - aero_compression * 0.8) as f64,
            (0.068 - aero_compression * 0.8) as f64,
        ];
        raw.player.suspension_deflection = [
            (0.018 + aero_compression * 0.7) as f64,
            (0.018 + aero_compression * 0.7) as f64,
            (0.020 + aero_compression * 0.6) as f64,
            (0.020 + aero_compression * 0.6) as f64,
        ];
        raw.player.camber = [-0.061, -0.061, -0.043, -0.043];

        // Populate a realistic 10-car multi-class field for Relative & Proximity Radar widgets.
        let ai_defs: [(i32, i32, i32, &str, i32, f32, f32); 9] = [
            (1, 1, 11, "Maximilian Götz", 1703, 180.0, -0.5),
            (2, 2, 24, "L. Vanthoor", 1703, 72.0, 0.4),
            (3, 3, 7, "C. Engelhart", 1703, 31.0, -0.8),
            // Oscillating close battle car passing through < 12m -> <= 8m -> < 3m zones
            (4, 5, 33, "D. Juncadella", 1703, (self.sim_time_sec * 0.45).sin() * 14.0, 2.35),
            (5, 6, 48, "S. Mueller GT3", 1703, -44.0, 0.0),
            (6, 7, 19, "A. Estre", 1703, -95.0, -0.6),
            (7, 8, 88, "R. Marciello", 2104, -145.0, 0.3), // GT4 class
            (8, 9, 55, "M. Bortolotti", 2104, 14.0, -2.6), // close GT4 traffic
            (9, 10, 14, "K. Bachler", 2104, -220.0, 0.0),
        ];

        let mut self_entry: R3eDriverData = unsafe { std::mem::zeroed() };
        self_entry.driver_info.slot_id = 0;
        self_entry.driver_info.car_number = 92;
        self_entry.driver_info.class_id = 1703;
        self_entry.driver_info.name = encode_c_utf8("Erich Mock");
        self_entry.driver_info.car_width = 2.02;
        self_entry.driver_info.car_length = 4.63;
        self_entry.driver_info.rating = 1850.0;
        self_entry.driver_info.reputation = 82.0;
        self_entry.place = 4;
        self_entry.lap_distance = self.lap_distance_m;
        self_entry.lap_distance_fraction = raw.lap_distance_fraction;
        self_entry.sector_time_previous_self = self.sector_times_prev;
        self_entry.sector_time_best_self = [30.2, 34.1, 26.9];
        self_entry.sector_time_current_self = [30.1, 34.4, -1.0];
        self_entry.tire_subtype_front = 1; // Medium
        self_entry.position = R3eVec3F32 { x: px, y: 0.0, z: pz };
        self_entry.orientation = R3eVec3F32 {
            x: 0.0,
            y: pyaw,
            z: 0.0,
        };
        self_entry.completed_laps = self.completed_laps;
        self_entry.car_speed = self.speed_ms;
        self_entry.in_pitlane = raw.in_pitlane;
        raw.all_drivers_data_1[0] = self_entry;

        for (i, (slot, place, num, name, class_id, rel_dist_m, lane_right)) in
            ai_defs.iter().enumerate()
        {
            let mut d: R3eDriverData = unsafe { std::mem::zeroed() };
            let dist = (self.lap_distance_m + *rel_dist_m).rem_euclid(track_len);
            let (ax, az, ayaw) = pose_on_ring(dist, *lane_right);
            d.driver_info.slot_id = *slot;
            d.driver_info.car_number = *num;
            d.driver_info.class_id = *class_id;
            d.driver_info.name = encode_c_utf8(name);
            d.driver_info.car_width = if *class_id == 1703 { 2.02 } else { 1.94 };
            d.driver_info.car_length = if *class_id == 1703 { 4.63 } else { 4.48 };
            d.driver_info.rating = 1650.0 + (*place as f32) * 120.0;
            d.driver_info.reputation = 78.0 + (*place as f32) * 1.5;
            d.place = *place;
            d.lap_distance = dist;
            d.lap_distance_fraction = (dist / track_len).clamp(0.0, 1.0);
            d.sector_time_previous_self = [
                30.1 + (*place as f32) * 0.12,
                34.2 + (*place as f32) * 0.15,
                27.1 + (*place as f32) * 0.08,
            ];
            d.sector_time_best_self = [
                29.9 + (*place as f32) * 0.08,
                33.9 + (*place as f32) * 0.10,
                26.8 + (*place as f32) * 0.07,
            ];
            d.sector_time_current_self = [
                29.9 + (*place as f32) * 0.07,
                34.1 + (*place as f32) * 0.12,
                -1.0,
            ];
            d.tire_subtype_front = match *place % 3 {
                0 => 0, // Soft
                1 => 1, // Medium
                _ => 2, // Hard
            };
            d.position = R3eVec3F32 { x: ax, y: 0.0, z: az };
            d.orientation = R3eVec3F32 {
                x: 0.0,
                y: ayaw,
                z: 0.0,
            };
            d.completed_laps = if *class_id == 2104 {
                (self.completed_laps - 1).max(0)
            } else {
                self.completed_laps
            };
            d.car_speed = self.speed_ms;
            d.in_pitlane = 0;
            raw.all_drivers_data_1[i + 1] = d;
        }
        raw.num_cars = (ai_defs.len() + 1) as i32;
        raw.best_individual_sector_time_leader = [29.98, 33.98, 26.87];

        if let Some(fault) = self.pending_fault.take() {
            match fault {
                PendingFault::NanSpeed => raw.car_speed = f32::NAN,
                PendingFault::InfDistance => raw.lap_distance = f32::INFINITY,
                PendingFault::CorruptJump(delta_m) => {
                    raw.lap_distance = (self.lap_distance_m + delta_m).clamp(0.0, track_len);
                }
            }
        }

        raw
    }
}

/// Runs a `MockTelemetryGenerator` on a background 60 Hz thread publishing into Win32
/// shared memory (`$R3E` or a test mapping name).
pub struct MockSharedMemoryRunner {
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl MockSharedMemoryRunner {
    pub fn start(mapping_name: String, profile: MockProfile) -> Result<Self, SharedMemoryError> {
        if mapping_exists(&mapping_name) {
            return Err(SharedMemoryError::CreateFailed {
                name: format!("{mapping_name} (already exists — simulator may be running)"),
                code: 183, // ERROR_ALREADY_EXISTS
            });
        }

        let mut writer = SharedMemoryWriter::create(&mapping_name)?;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);

        let worker = thread::Builder::new()
            .name("r3e-mock-60hz".to_string())
            .spawn(move || {
                let mut gen = MockTelemetryGenerator::new(profile);
                let tick = Duration::from_secs_f64(1.0 / MOCK_HZ as f64);
                let mut next_tick = Instant::now();

                while !stop_clone.load(Ordering::Relaxed) {
                    let frame = gen.next_frame(MOCK_DT_SEC);
                    writer.write_raw(&frame);
                    next_tick += tick;
                    let now = Instant::now();
                    if next_tick > now {
                        thread::sleep(next_tick - now);
                    } else {
                        next_tick = now;
                    }
                }
            })
            .expect("Failed to spawn mock 60 Hz thread");

        Ok(Self {
            stop_flag,
            worker: Some(worker),
        })
    }

    pub fn is_running(&self) -> bool {
        !self.stop_flag.load(Ordering::Relaxed)
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for MockSharedMemoryRunner {
    fn drop(&mut self) {
        self.stop();
    }
}
