//! Hot-Path telemetry collector state machine (Sections 2.4, 4.1, 4.4, and 11.2).
//!
//! Reads `$R3E` at 60 Hz, validates frames, manages session & lap lifecycles, updates a
//! lock-free/RwLock RAM snapshot for the UI, and dispatches completed or aborted laps
//! to the Cold-Path `BatchWriter` without ever running SQL queries on the 60 Hz loop.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::core::audio::audio_engine::AudioEngineHandle;
use crate::core::audio::engineer::RaceEngineerTracker;
use crate::core::db::batch_writer::{BatchWriterHandle, CompletedLapPayload};
use crate::core::db::repository::NewSessionRecord;

use super::braking::{BrakingAlertSnapshot, BrakingTracker, GripConfigStore, WheelTelemetryInputs};
use super::damage::{DamageDiagnosticSnapshot, DamageDiagnosticTracker};
use super::delta::{DeltaReferenceMode, DeltaReferenceStore, ReferenceLapCurve};
use super::fuel::{FuelConsumptionTracker, FuelStrategySnapshot};
use super::normalizer::{interpolate_lap_samples, RawLapSample};
use super::opponents::{extract_opponents_and_radar, RadarContact, RelativeDriverEntry};
use super::r3e_binding::{
    R3eShared, R3E_SESSION_PRACTICE, R3E_SESSION_QUALIFY, R3E_SESSION_RACE, R3E_SESSION_WARMUP,
};
use super::shared_memory::SharedMemoryReader;
use super::validator::{classify_distance_transition, validate_raw_frame, DistanceTransition, ValidatedFrame};

const DISCONNECTED_POLL_INTERVAL: Duration = Duration::from_millis(1000);
const ACTIVE_TICK_INTERVAL: Duration = Duration::from_nanos(16_666_667);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CollectorState {
    Disconnected,
    WaitingSession,
    InMenu,
    OnTrack,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTelemetrySnapshot {
    pub track_name: String,
    pub layout_name: String,
    pub track_length_m: f32,
    pub car_name: String,
    pub player_name: String,
    pub in_replay: bool,
    pub flag_black: bool,
    pub flag_yellow: bool,
    pub flag_blue: bool,
    pub flag_white: bool,
    pub flag_checkered: bool,
    pub flag_black_and_white: bool,
    pub flag_green: bool,
    pub session_type: i32,
    pub session_phase: i32,
    pub session_time_remaining_sec: f32,
    pub number_of_laps: i32,
    pub position: i32,
    pub incident_points: i32,
    pub completed_laps: i32,
    pub lap_distance_m: f32,
    pub lap_time_current_sec: f32,
    pub lap_time_best_sec: f32,
    pub lap_time_previous_sec: f32,
    pub session_best_lap_sec: Option<f32>,
    pub current_lap_valid: bool,
    pub in_pitlane: bool,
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
    pub g_lat: f32,
    pub g_lon: f32,
    pub fuel_left_l: f32,
    pub fuel_capacity_l: f32,
    pub fuel_strategy: FuelStrategySnapshot,
    pub relative_entries: Vec<RelativeDriverEntry>,
    pub radar_contacts: Vec<RadarContact>,
    pub self_car_width_m: f32,
    pub self_car_length_m: f32,
    pub tyre_temp_zones_c: [[f32; 3]; 4],
    pub tyre_temp_avg_c: [f32; 4],
    pub tyre_wear_pct: [f32; 4],
    pub tyre_pressure_kpa: [f32; 4],
    pub brake_temp_c: [f32; 4],
    pub live_delta_sec: Option<f32>,
    pub delta_reference_mode: DeltaReferenceMode,
    pub delta_reference_label: Option<String>,
    pub braking_alert: BrakingAlertSnapshot,
    pub damage_diag: DamageDiagnosticSnapshot,
}

impl From<&ValidatedFrame> for LiveTelemetrySnapshot {
    fn from(f: &ValidatedFrame) -> Self {
        Self {
            track_name: f.track_name.clone(),
            layout_name: f.layout_name.clone(),
            track_length_m: f.track_length_m,
            car_name: f.car_name.clone(),
            player_name: f.player_name.clone(),
            in_replay: f.game_in_replay,
            flag_black: f.black_flag,
            flag_yellow: f.flag_yellow,
            flag_blue: f.flag_blue,
            flag_white: f.flag_white,
            flag_checkered: f.flag_checkered,
            flag_black_and_white: f.flag_black_and_white,
            flag_green: f.flag_green,
            session_type: f.session_type,
            session_phase: f.session_phase,
            session_time_remaining_sec: f.session_time_remaining_sec,
            number_of_laps: f.number_of_laps,
            position: f.position,
            incident_points: f.incident_points,
            completed_laps: f.completed_laps,
            lap_distance_m: f.lap_distance_m,
            lap_time_current_sec: f.lap_time_current_sec,
            lap_time_best_sec: f.lap_time_best_sec,
            lap_time_previous_sec: f.lap_time_previous_sec,
            session_best_lap_sec: f.lap_time_best_leader_sec,
            current_lap_valid: f.current_lap_valid,
            in_pitlane: f.in_pitlane,
            speed_kmh: f.speed_kmh,
            rpm: f.rpm,
            max_rpm: f.max_rpm,
            upshift_rpm: f.upshift_rpm,
            gear: f.gear,
            throttle_pct: f.throttle_pct,
            brake_pct: f.brake_pct,
            clutch_pct: f.clutch_pct,
            steer_norm: f.steer_norm,
            steer_wheel_range_deg: f.steer_wheel_range_deg,
            steer_angle_deg: f.steer_angle_deg,
            tc_active: f.tc_active,
            abs_active: f.abs_active,
            tc_setting: f.tc_setting,
            abs_setting: f.abs_setting,
            g_lat: f.g_lat,
            g_lon: f.g_lon,
            fuel_left_l: f.fuel_left_l,
            fuel_capacity_l: f.fuel_capacity_l,
            fuel_strategy: FuelStrategySnapshot {
                fuel_left_l: f.fuel_left_l,
                fuel_capacity_l: f.fuel_capacity_l,
                ..FuelStrategySnapshot::default()
            },
            relative_entries: Vec::new(),
            radar_contacts: Vec::new(),
            self_car_width_m: 2.02,
            self_car_length_m: 4.65,
            tyre_temp_zones_c: f.tyre_temp_zones_c,
            tyre_temp_avg_c: f.tyre_temp_avg_c,
            tyre_wear_pct: f.tyre_wear_pct,
            tyre_pressure_kpa: f.tyre_pressure_kpa,
            brake_temp_c: f.brake_temp_c,
            live_delta_sec: f.time_delta_best_self_sec,
            delta_reference_mode: DeltaReferenceMode::SessionBest,
            delta_reference_label: None,
            braking_alert: BrakingAlertSnapshot::default(),
            damage_diag: DamageDiagnosticSnapshot::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CollectorRuntimeSnapshot {
    pub state: CollectorState,
    pub active_session_id: Option<i64>,
    pub frames_read: u64,
    pub frames_rejected: u64,
    pub active_lap_buffer_len: usize,
    pub last_error: Option<String>,
    pub snapshot: Option<LiveTelemetrySnapshot>,
}

impl Default for CollectorRuntimeSnapshot {
    fn default() -> Self {
        Self {
            state: CollectorState::Disconnected,
            active_session_id: None,
            frames_read: 0,
            frames_rejected: 0,
            active_lap_buffer_len: 0,
            last_error: None,
            snapshot: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SessionIdentity {
    track_id: i32,
    layout_id: i32,
    car_id: i32,
    session_type: i32,
}

struct ActiveLapAccumulator {
    lap_number: i32,
    is_valid: bool,
    is_outlap: bool,
    is_inlap: bool,
    fuel_start_l: Option<f32>,
    last_fuel_l: f32,
    max_speed_kmh: f32,
    min_speed_kmh: f32,
    speed_sum_kmh: f64,
    speed_count: u64,
    last_lap_time_sec: f32,
    raw_samples: Vec<RawLapSample>,
}

impl ActiveLapAccumulator {
    fn new(frame: &ValidatedFrame) -> Self {
        Self {
            lap_number: frame.completed_laps + 1,
            is_valid: frame.current_lap_valid && !frame.black_flag,
            is_outlap: frame.in_pitlane,
            is_inlap: false,
            fuel_start_l: Some(frame.fuel_left_l),
            last_fuel_l: frame.fuel_left_l,
            max_speed_kmh: frame.speed_kmh,
            min_speed_kmh: frame.speed_kmh,
            speed_sum_kmh: 0.0,
            speed_count: 0,
            last_lap_time_sec: frame.lap_time_current_sec,
            raw_samples: Vec::with_capacity(8192),
        }
    }

    fn reset(&mut self, frame: &ValidatedFrame) {
        self.lap_number = frame.completed_laps + 1;
        self.is_valid = frame.current_lap_valid && !frame.black_flag;
        self.is_outlap = frame.in_pitlane;
        self.is_inlap = false;
        self.fuel_start_l = Some(frame.fuel_left_l);
        self.last_fuel_l = frame.fuel_left_l;
        self.max_speed_kmh = frame.speed_kmh;
        self.min_speed_kmh = frame.speed_kmh;
        self.speed_sum_kmh = 0.0;
        self.speed_count = 0;
        self.last_lap_time_sec = frame.lap_time_current_sec;
        self.raw_samples.clear();
    }

    fn push_frame(&mut self, frame: &ValidatedFrame) {
        if !frame.current_lap_valid || frame.black_flag {
            self.is_valid = false;
        }
        if frame.in_pitlane && self.raw_samples.len() > 10 {
            self.is_inlap = true;
        }
        if frame.speed_kmh > self.max_speed_kmh {
            self.max_speed_kmh = frame.speed_kmh;
        }
        if frame.speed_kmh < self.min_speed_kmh {
            self.min_speed_kmh = frame.speed_kmh;
        }
        self.speed_sum_kmh += frame.speed_kmh as f64;
        self.speed_count += 1;
        self.last_fuel_l = frame.fuel_left_l;
        self.last_lap_time_sec = frame.lap_time_current_sec;
        self.raw_samples.push(RawLapSample::from_frame(frame));
    }

    fn avg_speed(&self) -> Option<f32> {
        if self.speed_count > 0 {
            Some((self.speed_sum_kmh / self.speed_count as f64) as f32)
        } else {
            None
        }
    }

    fn fuel_used(&self) -> Option<f32> {
        self.fuel_start_l.map(|start| (start - self.last_fuel_l).max(0.0))
    }
}

fn session_type_name(session_type: i32) -> &'static str {
    match session_type {
        R3E_SESSION_PRACTICE => "Practice",
        R3E_SESSION_QUALIFY => "Qualify",
        R3E_SESSION_RACE => "Race",
        R3E_SESSION_WARMUP => "Warmup",
        _ => "Unknown",
    }
}

/// Core state-machine processor separated from threading/Win32 I/O so it can be unit tested
/// deterministically frame-by-frame.
pub struct TelemetryProcessor {
    writer: BatchWriterHandle,
    delta_store: DeltaReferenceStore,
    fuel_tracker: FuelConsumptionTracker,
    braking_tracker: BrakingTracker,
    damage_tracker: DamageDiagnosticTracker,
    engineer_tracker: RaceEngineerTracker,
    audio_handle: Option<AudioEngineHandle>,
    grip_config: GripConfigStore,
    active_setup_id: Arc<AtomicI64>,
    state: CollectorState,
    active_session_id: Option<i64>,
    active_session_key: Option<SessionIdentity>,
    seeded_combo_key: Option<(i32, i32, i32)>,
    track_length_m: f32,
    prev_frame: Option<ValidatedFrame>,
    consecutive_distance_rejects: u32,
    prev_cut_warnings: i32,
    lap_acc: Option<ActiveLapAccumulator>,
    frames_read: u64,
    frames_rejected: u64,
    last_error: Option<String>,
    last_snapshot: Option<LiveTelemetrySnapshot>,
    lap_invalidated_by_cut: bool,
}

impl TelemetryProcessor {
    pub fn new(writer: BatchWriterHandle) -> Self {
        Self::with_delta_store(
            writer,
            DeltaReferenceStore::new(),
            GripConfigStore::default(),
            Arc::new(AtomicI64::new(0)),
        )
    }

    pub fn with_delta_store(
        writer: BatchWriterHandle,
        delta_store: DeltaReferenceStore,
        grip_config: GripConfigStore,
        active_setup_id: Arc<AtomicI64>,
    ) -> Self {
        Self::with_services(writer, delta_store, grip_config, active_setup_id, None)
    }

    pub fn with_services(
        writer: BatchWriterHandle,
        delta_store: DeltaReferenceStore,
        grip_config: GripConfigStore,
        active_setup_id: Arc<AtomicI64>,
        audio_handle: Option<AudioEngineHandle>,
    ) -> Self {
        Self {
            writer,
            delta_store,
            fuel_tracker: FuelConsumptionTracker::new(),
            braking_tracker: BrakingTracker::new(),
            damage_tracker: DamageDiagnosticTracker::new(),
            engineer_tracker: RaceEngineerTracker::new(),
            audio_handle,
            grip_config,
            active_setup_id,
            state: CollectorState::Disconnected,
            active_session_id: None,
            active_session_key: None,
            seeded_combo_key: None,
            track_length_m: 0.0,
            prev_frame: None,
            consecutive_distance_rejects: 0,
            prev_cut_warnings: 0,
            lap_acc: None,
            frames_read: 0,
            frames_rejected: 0,
            last_error: None,
            last_snapshot: None,
            lap_invalidated_by_cut: false,
        }
    }

    pub fn state(&self) -> CollectorState {
        self.state
    }

    pub fn runtime_snapshot(&self) -> CollectorRuntimeSnapshot {
        CollectorRuntimeSnapshot {
            state: self.state,
            active_session_id: self.active_session_id,
            frames_read: self.frames_read,
            frames_rejected: self.frames_rejected,
            active_lap_buffer_len: self
                .lap_acc
                .as_ref()
                .map(|a| a.raw_samples.len())
                .unwrap_or(0),
            last_error: self.last_error.clone(),
            snapshot: self.last_snapshot.clone(),
        }
    }

    /// Processes a single raw `$R3E` block.
    pub fn process_raw_frame(&mut self, raw: &R3eShared) {
        self.frames_read += 1;

        let frame = match validate_raw_frame(raw) {
            Ok(f) => f,
            Err(err) => {
                self.frames_rejected += 1;
                self.last_error = Some(err.to_string());
                return;
            }
        };

        let mut snap = LiveTelemetrySnapshot::from(&frame);

        // One-shot Cold-Path historical seed when `(track_id, layout_id, car_id)` changes
        // (including while sitting in the garage before clicking Drive).
        if frame.track_id > 0 && frame.car_id > 0 && frame.track_length_m > 0.0 {
            let combo_key = (frame.track_id, frame.layout_id, frame.car_id);
            if self.seeded_combo_key != Some(combo_key) {
                if let Ok(seed) = self.writer.load_combo_seed_sync(
                    frame.track_id,
                    frame.layout_id,
                    frame.car_id,
                ) {
                    self.fuel_tracker.reset();
                    self.fuel_tracker.set_historical_seed(
                        seed.fuel_pace_seed.avg_fuel_per_lap_l,
                        seed.fuel_pace_seed.avg_lap_time_sec,
                        seed.fuel_pace_seed.best_lap_time_sec,
                        seed.fuel_pace_seed.clean_lap_count,
                    );
                    self.braking_tracker.reset();
                    if let Some(samples) = seed.historical_seed_samples {
                        self.braking_tracker
                            .update_zones_from_samples(&samples, frame.track_length_m, None);
                    }
                    self.damage_tracker.reset();
                }
                self.seeded_combo_key = Some(combo_key);
            }
        }

        let (delta, mode, label) = self.delta_store.evaluate_live(
            frame.lap_distance_m,
            frame.lap_time_current_sec,
            frame.time_delta_best_self_sec,
        );
        snap.live_delta_sec = delta;
        snap.delta_reference_mode = mode;
        snap.delta_reference_label = label;

        let active_curve = self.delta_store.active_curve();
        let ref_lap_time = active_curve
            .as_ref()
            .map(|c| c.lap_time_sec)
            .filter(|&t| t > 0.0)
            .or_else(|| (frame.lap_time_best_sec > 0.0).then_some(frame.lap_time_best_sec))
            .or_else(|| (frame.lap_time_previous_sec > 0.0).then_some(frame.lap_time_previous_sec))
            .unwrap_or(0.0);
        snap.fuel_strategy = self.fuel_tracker.snapshot_with_race_plan(
            frame.fuel_left_l,
            frame.fuel_capacity_l,
            frame.session_type,
            frame.session_length_format,
            frame.session_time_remaining_sec,
            frame.number_of_laps,
            frame.race_session_laps,
            frame.race_session_minutes,
            frame.completed_laps,
            frame.lap_distance_fraction,
            ref_lap_time,
            frame.sim_fuel_per_lap_l,
            frame.lap_time_best_leader_sec,
            frame.track_length_m,
        );
        let opps = extract_opponents_and_radar(raw, frame.track_length_m, active_curve.as_ref());
        snap.relative_entries = opps.relative_entries;
        snap.radar_contacts = opps.radar_contacts;
        snap.self_car_width_m = opps.self_car_width_m;
        snap.self_car_length_m = opps.self_car_length_m;
        let (pressure_min_kpa, pressure_max_kpa) = self.grip_config.get_pressure_window_kpa();
        let wheel_inputs = WheelTelemetryInputs {
            speed_kmh: frame.speed_kmh,
            throttle_pct: frame.throttle_pct,
            brake_pct: frame.brake_pct,
            g_lat: frame.g_lat,
            g_lon: frame.g_lon,
            raw_grip: frame.tyre_grip,
            dirt: frame.tyre_dirt,
            flatspot: frame.tyre_flatspot,
            mtrl: frame.tyre_on_mtrl,
            temp_zones_c: frame.tyre_temp_zones_c,
            temp_avg_c: frame.tyre_temp_avg_c,
            pressure_kpa: frame.tyre_pressure_kpa,
            wear_pct: frame.tyre_wear_pct,
            tyre_speed_ms: frame.tyre_speed_ms,
            pressure_min_kpa,
            pressure_max_kpa,
        };
        snap.braking_alert = self.braking_tracker.evaluate_detailed(
            frame.lap_distance_m,
            frame.track_length_m,
            &wheel_inputs,
        );
        snap.damage_diag = self.damage_tracker.evaluate(&frame);
        if frame.game_in_replay {
            // Replay mode: publish minimal live snapshot for the dedicated Replay HUD card,
            // but keep race engineer silent and never record laps/sessions to SQLite.
            self.last_snapshot = Some(snap);
            self.state = CollectorState::OnTrack;
            return;
        }
        if let Some(ref audio) = self.audio_handle {
            self.engineer_tracker.evaluate(
                Instant::now(),
                &frame,
                &snap.fuel_strategy,
                &snap.relative_entries,
                &snap.braking_alert,
                &snap.damage_diag,
                pressure_min_kpa,
                pressure_max_kpa,
                audio,
            );
        }
        self.last_snapshot = Some(snap);

        if frame.game_in_menus {
            self.state = CollectorState::InMenu;
            return;
        }

        if frame.track_id <= 0 || frame.track_length_m <= 0.0 {
            self.state = CollectorState::WaitingSession;
            return;
        }

        if frame.game_paused {
            self.state = CollectorState::Paused;
            // Freeze lap accumulation and timers while paused (Section 11.2)
            return;
        }

        self.state = CollectorState::OnTrack;

        // Detect new or changed session
        let session_key = SessionIdentity {
            track_id: frame.track_id,
            layout_id: frame.layout_id,
            car_id: frame.car_id,
            session_type: frame.session_type,
        };

        if self.active_session_key.as_ref() != Some(&session_key) {
            self.flush_aborted_lap_and_end_session();
            self.delta_store.clear_session_best();
            self.fuel_tracker.reset_live_session();
            let active_setup = {
                let id = self.active_setup_id.load(Ordering::Relaxed);
                (id > 0).then_some(id)
            };
            let rec = NewSessionRecord {
                track_id: frame.track_id,
                track_name: frame.track_name.clone(),
                layout_id: frame.layout_id,
                track_length_m: frame.track_length_m,
                car_id: frame.car_id,
                car_name: frame.car_name.clone(),
                session_type: session_type_name(frame.session_type).to_string(),
                ambient_temp_c: frame.ambient_temp_c,
                track_temp_c: frame.track_temp_c,
                setup_id: active_setup,
                started_at: Utc::now().to_rfc3339(),
            };
            match self.writer.start_session_with_seed_sync(rec) {
                Ok(outcome) => {
                    self.active_session_id = Some(outcome.session_id);
                    self.active_session_key = Some(session_key);
                    self.seeded_combo_key = Some((frame.track_id, frame.layout_id, frame.car_id));
                    self.track_length_m = frame.track_length_m;
                    self.fuel_tracker.set_historical_seed(
                        outcome.fuel_pace_seed.avg_fuel_per_lap_l,
                        outcome.fuel_pace_seed.avg_lap_time_sec,
                        outcome.fuel_pace_seed.best_lap_time_sec,
                        outcome.fuel_pace_seed.clean_lap_count,
                    );
                    self.braking_tracker.reset();
                    if let Some(seed) = outcome.historical_seed_samples {
                        self.braking_tracker
                            .update_zones_from_samples(&seed, frame.track_length_m, None);
                    }
                    self.damage_tracker.reset();
                    self.engineer_tracker.reset();
                    self.prev_cut_warnings = frame.cut_track_warnings;
                    self.lap_invalidated_by_cut = false;
                    let mut acc = ActiveLapAccumulator::new(&frame);
                    acc.push_frame(&frame);
                    self.lap_acc = Some(acc);
                    self.prev_frame = Some(frame);
                }
                Err(err) => {
                    self.last_error = Some(err);
                }
            }
            return;
        }

        // Detect cut-track warnings increment on active lap
        if frame.cut_track_warnings > self.prev_cut_warnings {
            self.lap_invalidated_by_cut = true;
            if let Some(acc) = self.lap_acc.as_mut() {
                acc.is_valid = false;
            }
        }
        self.prev_cut_warnings = frame.cut_track_warnings;

        if let Some(prev) = self.prev_frame.as_ref() {
            match classify_distance_transition(prev, &frame) {
                DistanceTransition::CorruptDistanceJump => {
                    self.consecutive_distance_rejects += 1;
                    // Discard isolated single-frame glitches (up to 3 frames / ~50 ms).
                    // If the jump persists, re-sync `prev_frame` instead of deadlocking forever.
                    if self.consecutive_distance_rejects <= 3 {
                        self.frames_rejected += 1;
                        self.last_error = Some(format!(
                            "Discarded corrupt distance jump: {:.1} m -> {:.1} m",
                            prev.lap_distance_m, frame.lap_distance_m
                        ));
                        return;
                    }
                    self.consecutive_distance_rejects = 0;
                    self.last_error = Some(format!(
                        "Re-synced persistent distance jump: {:.1} m -> {:.1} m",
                        prev.lap_distance_m, frame.lap_distance_m
                    ));
                    if let Some(acc) = self.lap_acc.as_mut() {
                        acc.reset(&frame);
                        acc.is_valid = false;
                        acc.push_frame(&frame);
                    }
                    self.lap_invalidated_by_cut = false;
                    self.prev_frame = Some(frame);
                    return;
                }
                DistanceTransition::TeleportOrReset => {
                    self.consecutive_distance_rejects = 0;
                    // Discard active lap samples and reset accumulator (Section 11.2)
                    self.fuel_tracker.record_teleport_or_abort();
                    self.last_error = Some(format!(
                        "Teleport/reset detected ({:.1} m -> {:.1} m); discarding active lap samples",
                        prev.lap_distance_m, frame.lap_distance_m
                    ));
                    if let Some(acc) = self.lap_acc.as_mut() {
                        acc.reset(&frame);
                        acc.is_valid = false;
                    } else {
                        let mut acc = ActiveLapAccumulator::new(&frame);
                        acc.is_valid = false;
                        self.lap_acc = Some(acc);
                    }
                    self.lap_invalidated_by_cut = false;
                    self.prev_frame = Some(frame);
                    return;
                }
                DistanceTransition::FinishLineCrossing => {
                    self.consecutive_distance_rejects = 0;
                    self.commit_completed_lap(&frame);
                    if let Some(acc) = self.lap_acc.as_mut() {
                        acc.reset(&frame);
                        acc.push_frame(&frame);
                    } else {
                        let mut acc = ActiveLapAccumulator::new(&frame);
                        acc.push_frame(&frame);
                        self.lap_acc = Some(acc);
                    }
                    self.lap_invalidated_by_cut = false;
                    self.prev_frame = Some(frame);
                    return;
                }
                DistanceTransition::NormalAdvance => {
                    self.consecutive_distance_rejects = 0;
                }
            }
        }

        if let Some(acc) = self.lap_acc.as_mut() {
            if self.lap_invalidated_by_cut {
                acc.is_valid = false;
            }
            acc.push_frame(&frame);
        } else {
            let mut acc = ActiveLapAccumulator::new(&frame);
            acc.push_frame(&frame);
            self.lap_acc = Some(acc);
        }

        self.prev_frame = Some(frame);
    }

    fn commit_completed_lap(&mut self, crossing_frame: &ValidatedFrame) {
        let Some(session_id) = self.active_session_id else {
            return;
        };
        let Some(acc) = self.lap_acc.as_ref() else {
            return;
        };
        if acc.raw_samples.is_empty() {
            return;
        }

        let lap_time_sec = if crossing_frame.lap_time_previous_sec > 0.0 {
            crossing_frame.lap_time_previous_sec
        } else {
            acc.last_lap_time_sec
        };

        let s1 = (crossing_frame.sector_times_previous[0] > 0.0)
            .then_some(crossing_frame.sector_times_previous[0]);
        let s2 = (crossing_frame.sector_times_previous[1] > 0.0)
            .then_some(crossing_frame.sector_times_previous[1]);
        let s3 = (crossing_frame.sector_times_previous[2] > 0.0)
            .then_some(crossing_frame.sector_times_previous[2]);

        let is_valid = acc.is_valid && !self.lap_invalidated_by_cut;
        let fuel_used = acc.fuel_used();
        self.fuel_tracker.record_completed_lap_with_time(
            is_valid,
            acc.is_outlap,
            acc.is_inlap,
            fuel_used,
            (lap_time_sec > 1.0).then_some(lap_time_sec),
        );
        if is_valid && !acc.is_outlap && !acc.is_inlap && lap_time_sec > 0.0 {
            let normalized = interpolate_lap_samples(&acc.raw_samples, self.track_length_m);
            self.braking_tracker.update_zones_from_samples(
                &normalized,
                self.track_length_m,
                Some(lap_time_sec),
            );
            let label = format!("Sesión V{}", acc.lap_number);
            if let Some(curve) = ReferenceLapCurve::from_normalized_samples(
                label,
                lap_time_sec,
                self.track_length_m,
                &normalized,
            ) {
                self.delta_store
                    .maybe_update_session_best(true, false, false, curve);
            }
        }

        let payload = CompletedLapPayload {
            session_id,
            track_length_m: self.track_length_m,
            lap_number: acc.lap_number,
            lap_time_sec,
            sector_1_sec: s1,
            sector_2_sec: s2,
            sector_3_sec: s3,
            is_valid,
            is_outlap: acc.is_outlap,
            is_inlap: acc.is_inlap,
            fuel_start_l: acc.fuel_start_l,
            fuel_used_l: acc.fuel_used(),
            max_speed_kmh: Some(acc.max_speed_kmh),
            min_speed_kmh: Some(acc.min_speed_kmh),
            avg_speed_kmh: acc.avg_speed(),
            cover_full_track: true,
            raw_samples: acc.raw_samples.clone(),
        };

        if let Err(err) = self.writer.persist_lap(payload) {
            self.last_error = Some(err);
        }
    }

    /// Handles abrupt simulator crash / disconnect (Section 11.2):
    /// flushes the active partial lap as invalid (`is_valid = 0`), ends the session,
    /// and transitions back to `Disconnected`.
    pub fn handle_disconnect(&mut self, reason: Option<String>) {
        self.flush_aborted_lap_and_end_session();
        self.prev_frame = None;
        self.consecutive_distance_rejects = 0;
        self.seeded_combo_key = None;
        self.damage_tracker.reset();
        self.engineer_tracker.reset();
        self.last_snapshot = None;
        self.state = CollectorState::Disconnected;
        if let Some(msg) = reason {
            self.last_error = Some(msg);
        }
    }

    fn flush_aborted_lap_and_end_session(&mut self) {
        if let (Some(session_id), Some(acc)) = (self.active_session_id, self.lap_acc.take()) {
            if !acc.raw_samples.is_empty() && self.track_length_m > 0.0 {
                let payload = CompletedLapPayload {
                    session_id,
                    track_length_m: self.track_length_m,
                    lap_number: acc.lap_number,
                    lap_time_sec: acc.last_lap_time_sec,
                    sector_1_sec: None,
                    sector_2_sec: None,
                    sector_3_sec: None,
                    is_valid: false,
                    is_outlap: acc.is_outlap,
                    is_inlap: acc.is_inlap,
                    fuel_start_l: acc.fuel_start_l,
                    fuel_used_l: acc.fuel_used(),
                    max_speed_kmh: Some(acc.max_speed_kmh),
                    min_speed_kmh: Some(acc.min_speed_kmh),
                    avg_speed_kmh: acc.avg_speed(),
                    cover_full_track: false,
                    raw_samples: acc.raw_samples,
                };
                let _ = self.writer.persist_lap(payload);
            }
            let _ = self
                .writer
                .end_session(session_id, Utc::now().to_rfc3339());
        }
        self.active_session_id = None;
        self.active_session_key = None;
        self.track_length_m = 0.0;
        self.lap_invalidated_by_cut = false;
    }
}

/// Threaded collector driving `SharedMemoryReader` -> `TelemetryProcessor` -> `BatchWriter`.
pub struct TelemetryCollector {
    stop_flag: Arc<AtomicBool>,
    runtime: Arc<RwLock<CollectorRuntimeSnapshot>>,
    mapping_name: String,
    worker: Option<JoinHandle<()>>,
}

impl TelemetryCollector {
    pub fn spawn(mapping_name: impl Into<String>, writer: BatchWriterHandle) -> Self {
        Self::spawn_with_delta(
            mapping_name,
            writer,
            DeltaReferenceStore::new(),
            GripConfigStore::default(),
            Arc::new(AtomicI64::new(0)),
        )
    }

    pub fn spawn_with_delta(
        mapping_name: impl Into<String>,
        writer: BatchWriterHandle,
        delta_store: DeltaReferenceStore,
        grip_config: GripConfigStore,
        active_setup_id: Arc<AtomicI64>,
    ) -> Self {
        Self::spawn_with_services(
            mapping_name,
            writer,
            delta_store,
            grip_config,
            active_setup_id,
            None,
        )
    }

    pub fn spawn_with_services(
        mapping_name: impl Into<String>,
        writer: BatchWriterHandle,
        delta_store: DeltaReferenceStore,
        grip_config: GripConfigStore,
        active_setup_id: Arc<AtomicI64>,
        audio_handle: Option<AudioEngineHandle>,
    ) -> Self {
        let mapping_name = mapping_name.into();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let runtime = Arc::new(RwLock::new(CollectorRuntimeSnapshot::default()));

        let stop_clone = Arc::clone(&stop_flag);
        let runtime_clone = Arc::clone(&runtime);
        let name_clone = mapping_name.clone();

        let worker = thread::Builder::new()
            .name("r3e-telemetry-collector".to_string())
            .spawn(move || {
                let mut reader = SharedMemoryReader::new(&name_clone);
                let mut processor = TelemetryProcessor::with_services(
                    writer,
                    delta_store,
                    grip_config,
                    active_setup_id,
                    audio_handle,
                );
                let mut next_tick = Instant::now();
                let mut alive_check_counter: u32 = 0;

                while !stop_clone.load(Ordering::Relaxed) {
                    if !reader.is_connected() {
                        match reader.try_connect() {
                            Ok(true) => {
                                next_tick = Instant::now();
                                alive_check_counter = 0;
                                if let Ok(mut rt) = runtime_clone.write() {
                                    rt.state = CollectorState::WaitingSession;
                                    rt.last_error = None;
                                }
                            }
                            Ok(false) => {
                                thread::sleep(DISCONNECTED_POLL_INTERVAL);
                                continue;
                            }
                            Err(err) => {
                                if let Ok(mut rt) = runtime_clone.write() {
                                    rt.state = CollectorState::Disconnected;
                                    rt.last_error = Some(err.to_string());
                                }
                                thread::sleep(DISCONNECTED_POLL_INTERVAL);
                                continue;
                            }
                        }
                    }

                    // Periodically confirm the backing named mapping still exists (crash detection).
                    alive_check_counter = alive_check_counter.wrapping_add(1);
                    if alive_check_counter % 30 == 0 && !reader.is_backing_alive() {
                        reader.disconnect();
                        processor.handle_disconnect(Some(
                            "Shared memory mapping closed (simulator exited or crashed)".to_string(),
                        ));
                        if let Ok(mut rt) = runtime_clone.write() {
                            *rt = processor.runtime_snapshot();
                        }
                        thread::sleep(DISCONNECTED_POLL_INTERVAL);
                        continue;
                    }

                    match reader.read_raw() {
                        Ok(raw) => {
                            processor.process_raw_frame(&raw);
                            if let Ok(mut rt) = runtime_clone.write() {
                                *rt = processor.runtime_snapshot();
                            }
                        }
                        Err(err) => {
                            reader.disconnect();
                            processor.handle_disconnect(Some(err.to_string()));
                            if let Ok(mut rt) = runtime_clone.write() {
                                *rt = processor.runtime_snapshot();
                            }
                            thread::sleep(DISCONNECTED_POLL_INTERVAL);
                            continue;
                        }
                    }

                    next_tick += ACTIVE_TICK_INTERVAL;
                    let now = Instant::now();
                    if next_tick > now {
                        thread::sleep(next_tick - now);
                    } else {
                        next_tick = now;
                    }
                }

                if reader.is_connected() {
                    reader.disconnect();
                }
                processor.handle_disconnect(None);
                if let Ok(mut rt) = runtime_clone.write() {
                    *rt = processor.runtime_snapshot();
                }
            })
            .expect("Failed to spawn telemetry collector thread");

        Self {
            stop_flag,
            runtime,
            mapping_name,
            worker: Some(worker),
        }
    }

    pub fn mapping_name(&self) -> &str {
        &self.mapping_name
    }

    pub fn runtime_snapshot(&self) -> CollectorRuntimeSnapshot {
        self.runtime
            .read()
            .map(|r| r.clone())
            .unwrap_or_default()
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for TelemetryCollector {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::db::batch_writer::BatchWriter;
    use crate::core::db::connection::{open_database, query_foreign_keys, query_journal_mode};
    use crate::core::db::repository::{get_lap_samples, list_laps_for_session, list_sessions};
    use crate::core::telemetry::mock_generator::{
        MockProfile, MockSharedMemoryRunner, MockTelemetryGenerator, MOCK_DT_SEC,
        MOCK_TRACK_LENGTH_M,
    };

    fn temp_db_path(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("r3e_test_{tag}_{}_{nanos}.db", std::process::id()))
    }

    fn cleanup_db(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn sqlite_wal_mode_and_foreign_keys_enabled() {
        let path = temp_db_path("wal");
        let conn = open_database(&path).unwrap();
        assert_eq!(query_journal_mode(&conn).unwrap(), "wal");
        assert!(query_foreign_keys(&conn).unwrap());
        drop(conn);
        cleanup_db(&path);
    }

    #[test]
    fn three_full_mock_laps_persist_exact_5m_grid() {
        let path = temp_db_path("three_laps");
        let mut writer = BatchWriter::spawn(path.clone()).unwrap();
        let mut proc = TelemetryProcessor::new(writer.handle());
        let mut mock = MockTelemetryGenerator::new(MockProfile::default());

        // Step deterministic 60 Hz frames until 3 laps complete
        let mut ticks = 0u64;
        let mut first_frame_source = None;
        let mut first_frame_laps = None;
        let mut first_frame_time = None;
        while mock.completed_laps() < 3 && ticks < 25_000 {
            let raw = mock.next_frame(MOCK_DT_SEC);
            proc.process_raw_frame(&raw);
            if ticks == 0 {
                let fs = proc.runtime_snapshot().snapshot.unwrap().fuel_strategy;
                first_frame_source = Some(fs.estimate_source);
                first_frame_laps = fs.laps_remaining;
                first_frame_time = fs.time_remaining_sec;
            }
            ticks += 1;
        }
        assert_eq!(mock.completed_laps(), 3);
        // Brand-new DB starts immediately on Frame 1 with SimEstimate (`EST`)
        assert_eq!(
            first_frame_source,
            Some(crate::core::telemetry::fuel::FuelEstimateSource::SimEstimate)
        );
        assert!(first_frame_laps.unwrap_or(0) > 10);
        assert!(first_frame_time.unwrap_or(0.0) > 600.0);
        // After 3 clean laps, source upgrades to LiveMeasured (`VIVO`)
        assert_eq!(
            proc.runtime_snapshot().snapshot.unwrap().fuel_strategy.estimate_source,
            crate::core::telemetry::fuel::FuelEstimateSource::LiveMeasured
        );
        writer.handle().flush_sync().unwrap();

        let conn = open_database(&path).unwrap();
        let sessions = list_sessions(&conn).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].track_name, "Nürburgring Grand Prix");
        assert_eq!(sessions[0].lap_count, 3);

        let laps = list_laps_for_session(&conn, sessions[0].id).unwrap();
        assert_eq!(laps.len(), 3);
        for (idx, lap) in laps.iter().enumerate() {
            assert_eq!(lap.lap_number, (idx + 1) as i32);
            assert!(lap.is_valid);
            assert!(lap.lap_time_sec > 50.0 && lap.lap_time_sec < 150.0);
            assert!(lap.fuel_used_l.unwrap_or(0.0) > 1.0);
            assert_eq!(lap.sample_count, 726); // floor(3629 / 5) + 1

            let samples = get_lap_samples(&conn, lap.id).unwrap();
            assert_eq!(samples.len(), 726);
            assert!((samples[0].dist_m - 0.0).abs() < 1e-4);
            assert!((samples[725].dist_m - 3625.0).abs() < 1e-4);
            assert!(samples.iter().all(|s| s.all_floats_finite()));
        }

        // Verify fastest valid lap curve loader for Delta HistoricalBest mode
        let curve = crate::core::db::repository::get_fastest_valid_lap_curve(
            &conn,
            sessions[0].track_id,
            sessions[0].layout_id,
            sessions[0].car_id,
        )
        .unwrap()
        .expect("Expected historical best lap curve");
        assert_eq!(curve.times_sec.len(), 726);
        assert!(curve.validate().is_ok());

        // Verify segments_cache was populated automatically on Cold Path
        let cached = crate::core::db::repository::get_segments_cache(&conn, laps[0].id).unwrap();
        assert!(!cached.is_empty());

        // Phase 3 end-to-end: Setup CRUD + 1-click clone + diff + AI export contract (40-120 KB, zero null/NaN)
        let setup_a_id = crate::core::db::repository::create_setup(
            &conn,
            &crate::core::db::repository::NewSetupRecord {
                car_id: sessions[0].car_id,
                car_name: sessions[0].car_name.clone(),
                track_id: sessions[0].track_id,
                track_name: sessions[0].track_name.clone(),
                tag: "v1_base".to_string(),
                parent_setup_id: None,
                notes: Some("Base".to_string()),
                params_json: r#"{"aerodynamics":{"rear_wing_angle":9},"brakes":{"brake_bias_front":56.5}}"#.to_string(),
            },
        )
        .unwrap();
        let setup_b = crate::core::db::repository::clone_setup(&conn, setup_a_id, None).unwrap();
        assert_eq!(setup_b.tag, "v2_base");
        assert_eq!(setup_b.parent_setup_id, Some(setup_a_id));
        crate::core::db::repository::update_setup(
            &conn,
            setup_b.id,
            "v2_rear_wing_minus1",
            Some("Menos ala"),
            r#"{"aerodynamics":{"rear_wing_angle":8},"brakes":{"brake_bias_front":55.5}}"#,
        )
        .unwrap();
        let setup_a = crate::core::db::repository::get_setup_by_id(&conn, setup_a_id)
            .unwrap()
            .unwrap();
        let setup_b = crate::core::db::repository::get_setup_by_id(&conn, setup_b.id)
            .unwrap()
            .unwrap();

        let samples_a = get_lap_samples(&conn, laps[0].id).unwrap();
        let samples_b = get_lap_samples(&conn, laps[1].id).unwrap();
        let bundle = crate::core::exporter::json_builder::build_ai_export_bundle(
            crate::core::exporter::json_builder::ExportBuildInput {
                session_a: &sessions[0],
                session_b: &sessions[0],
                laps_a: &laps,
                laps_b: &laps,
                lap_a: &laps[0],
                lap_b: &laps[1],
                samples_a: &samples_a,
                samples_b: &samples_b,
                setup_a: Some(&setup_a),
                setup_b: Some(&setup_b),
            },
        )
        .unwrap();

        assert!(
            bundle.json_size_bytes >= 40_960 && bundle.json_size_bytes <= 122_880,
            "Expected JSON size within 40-120 KB, got {} bytes",
            bundle.json_size_bytes
        );
        crate::core::exporter::json_builder::validate_export_json_integrity(&bundle.json_content)
            .unwrap();
        assert!(bundle.prompt_with_json.contains("DESACOPLAMIENTO DE FACTORES"));
        assert!(bundle.prompt_with_json.contains("TRAMOS CRÍTICOS"));
        assert!(bundle.prompt_with_json.contains("RECOMENDACIÓN UNITARIA"));

        // Verify 10m subsampled CSV stepping
        let csv_lines: Vec<&str> = bundle.csv_content.lines().collect();
        assert!(csv_lines.len() > 300);
        assert!(csv_lines[1].starts_with("0.0,"));
        assert!(csv_lines[2].starts_with("10.0,"));
        assert!(csv_lines[3].starts_with("20.0,"));

        // Verify combo fuel stats query for Dashboard Pre-Race Fuel Calculator
        let combo_stats = crate::core::db::repository::list_combo_fuel_stats(&conn).unwrap();
        assert_eq!(combo_stats.len(), 1);
        assert_eq!(combo_stats[0].clean_lap_count, 3);
        assert!(combo_stats[0].avg_fuel_per_lap_l.unwrap_or(0.0) > 1.0);
        assert!(combo_stats[0].avg_lap_time_sec.unwrap_or(0.0) > 50.0);

        // Starting a brand-new processor on the same DB immediately seeds HistoricalDb (`HIST`) on Frame 1!
        let mut proc2 = TelemetryProcessor::new(writer.handle());
        let mut mock2 = MockTelemetryGenerator::new(MockProfile::default());
        proc2.process_raw_frame(&mock2.next_frame(MOCK_DT_SEC));
        let seed_fs = proc2.runtime_snapshot().snapshot.unwrap().fuel_strategy;
        assert_eq!(
            seed_fs.estimate_source,
            crate::core::telemetry::fuel::FuelEstimateSource::HistoricalDb
        );
        assert!(seed_fs.laps_remaining.unwrap_or(0) > 10);
        assert!(seed_fs.time_remaining_sec.unwrap_or(0.0) > 600.0);
        proc2.handle_disconnect(None);
        writer.handle().flush_sync().unwrap();

        drop(conn);
        writer.shutdown();
        cleanup_db(&path);
    }

    #[test]
    fn edge_cases_cut_track_corrupt_frames_teleport_pause_and_crash() {
        let path = temp_db_path("edge_cases");
        let mut writer = BatchWriter::spawn(path.clone()).unwrap();
        let mut proc = TelemetryProcessor::new(writer.handle());
        let mut mock = MockTelemetryGenerator::new(MockProfile::default());

        // Advance into Lap 1 and inject NaN, Inf, and corrupt jump
        for _ in 0..300 {
            proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        }
        mock.inject_nan_frame();
        proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        mock.inject_inf_frame();
        proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        mock.inject_corrupt_jump(500.0);
        proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        assert!(proc.runtime_snapshot().frames_rejected >= 3);

        // Pause freezes accumulation
        let buf_before_pause = proc.runtime_snapshot().active_lap_buffer_len;
        mock.set_paused(true);
        for _ in 0..120 {
            proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        }
        assert_eq!(proc.state(), CollectorState::Paused);
        assert_eq!(proc.runtime_snapshot().active_lap_buffer_len, buf_before_pause);
        mock.set_paused(false);

        // Cut track marks lap 1 invalid
        mock.trigger_cut_track();
        while mock.completed_laps() < 1 {
            proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        }

        // Advance well into lap 2, then teleport back to pits -> buffer discarded
        for _ in 0..2000 {
            proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        }
        assert!(proc.runtime_snapshot().active_lap_buffer_len > 1500);
        mock.trigger_teleport_to_pits();
        proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        assert_eq!(proc.runtime_snapshot().active_lap_buffer_len, 0);

        // Drive a bit more on aborted lap 2 and simulate abrupt crash / disconnect
        for _ in 0..120 {
            proc.process_raw_frame(&mock.next_frame(MOCK_DT_SEC));
        }
        proc.handle_disconnect(Some("Simulated crash".to_string()));
        assert_eq!(proc.state(), CollectorState::Disconnected);

        writer.handle().flush_sync().unwrap();

        let conn = open_database(&path).unwrap();
        let sessions = list_sessions(&conn).unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].ended_at.is_some());

        let laps = list_laps_for_session(&conn, sessions[0].id).unwrap();
        assert_eq!(laps.len(), 2);
        // Lap 1 invalid due to cut track
        assert!(!laps[0].is_valid);
        assert_eq!(laps[0].sample_count, 726);
        // Lap 2 flushed on disconnect with is_valid = 0 and partial samples
        assert!(!laps[1].is_valid);
        assert!(laps[1].sample_count > 0 && laps[1].sample_count < 726);

        drop(conn);
        writer.shutdown();
        cleanup_db(&path);
    }

    #[test]
    fn end_to_end_win32_shared_memory_pipeline() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let mapping = format!("Local\\$R3E_E2E_{}_{nanos}", std::process::id());
        let path = temp_db_path("e2e_win32");

        let mut writer = BatchWriter::spawn(path.clone()).unwrap();
        let mut collector = TelemetryCollector::spawn(&mapping, writer.handle());

        // Short 180 m circuit so a full lap completes in ~3-4 seconds at 60 Hz
        let profile = MockProfile {
            track_length_m: 180.0,
            track_name: "Short Test Oval".to_string(),
            ..MockProfile::default()
        };
        assert!(MOCK_TRACK_LENGTH_M > 1000.0);
        let mut mock_runner = MockSharedMemoryRunner::start(mapping.clone(), profile).unwrap();

        let deadline = Instant::now() + Duration::from_secs(12);
        while writer.handle().persisted_laps_count() < 1 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }

        // Stop mock abruptly to verify disconnect handling too
        mock_runner.stop();
        thread::sleep(Duration::from_millis(600));
        collector.stop();
        writer.handle().flush_sync().unwrap();

        let conn = open_database(&path).unwrap();
        let sessions = list_sessions(&conn).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].track_name, "Short Test Oval");

        let laps = list_laps_for_session(&conn, sessions[0].id).unwrap();
        assert!(
            laps.iter().any(|l| l.is_valid && l.sample_count == 37),
            "Expected at least 1 valid lap with 37 samples (0..=180 step 5m), got {laps:?}"
        );

        drop(conn);
        writer.shutdown();
        cleanup_db(&path);
    }
}
