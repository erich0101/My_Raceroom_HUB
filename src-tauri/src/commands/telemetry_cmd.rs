//! Tauri commands exposing Phase 1 telemetry collector controls and SQLite diagnostics.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crate::commands::hud_cmd::HudStateMutex;
use crate::core::audio::audio_engine::{AudioEngine, AudioEngineHandle};
use crate::core::db::batch_writer::{BatchWriter, BatchWriterHandle};
use crate::core::db::connection::open_database;
use crate::core::db::repository::{
    list_combo_fuel_stats, list_laps_for_session, list_sessions, ComboFuelStatsSummary,
    LapSummary, SessionSummary,
};
use crate::core::hud::win32_overlay::GlobalHotkeyListener;
use crate::core::telemetry::braking::GripConfigStore;
use crate::core::telemetry::collector::{CollectorState, LiveTelemetrySnapshot, TelemetryCollector};
use crate::core::telemetry::delta::DeltaReferenceStore;
use crate::core::telemetry::mock_generator::{MockProfile, MockSharedMemoryRunner};
use crate::core::telemetry::r3e_binding::R3E_SHARED_MEMORY_NAME;

pub struct AppState {
    pub db_path: PathBuf,
    pub writer_handle: BatchWriterHandle,
    pub delta_store: DeltaReferenceStore,
    pub grip_config: GripConfigStore,
    pub active_setup_id: std::sync::Arc<std::sync::atomic::AtomicI64>,
    pub hud: HudStateMutex,
    pub hotkeys: Mutex<Option<GlobalHotkeyListener>>,
    pub audio_handle: AudioEngineHandle,
    pub audio_engine: Mutex<Option<AudioEngine>>,
    pub writer: Mutex<Option<BatchWriter>>,
    pub collector: Mutex<Option<TelemetryCollector>>,
    pub mock_runner: Mutex<Option<MockSharedMemoryRunner>>,
}

impl AppState {
    pub fn shutdown(&self) {
        if let Ok(mut hk) = self.hotkeys.lock() {
            if let Some(mut listener) = hk.take() {
                listener.stop();
            }
        }
        if let Ok(mut mock) = self.mock_runner.lock() {
            if let Some(mut runner) = mock.take() {
                runner.stop();
            }
        }
        if let Ok(mut ae) = self.audio_engine.lock() {
            if let Some(mut engine) = ae.take() {
                engine.stop();
            }
        }
        if let Ok(mut collector) = self.collector.lock() {
            if let Some(mut c) = collector.take() {
                c.stop();
            }
        }
        if let Ok(mut writer) = self.writer.lock() {
            if let Some(mut w) = writer.take() {
                w.shutdown();
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectorStatusDto {
    pub state: CollectorState,
    pub mapping_name: String,
    pub mock_running: bool,
    pub active_session_id: Option<i64>,
    pub frames_read: u64,
    pub frames_rejected: u64,
    pub last_error: Option<String>,
    pub completed_laps_persisted: u64,
    pub active_lap_buffer_len: usize,
    pub db_path: String,
    pub snapshot: Option<LiveTelemetrySnapshot>,
}

#[tauri::command]
pub fn get_collector_status(state: State<'_, AppState>) -> Result<CollectorStatusDto, String> {
    let rt = state
        .collector
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|c| c.runtime_snapshot())
        .unwrap_or_default();

    let mock_running = state
        .mock_runner
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|r| r.is_running())
        .unwrap_or(false);

    Ok(CollectorStatusDto {
        state: rt.state,
        mapping_name: R3E_SHARED_MEMORY_NAME.to_string(),
        mock_running,
        active_session_id: rt.active_session_id,
        frames_read: rt.frames_read,
        frames_rejected: rt.frames_rejected,
        last_error: rt.last_error,
        completed_laps_persisted: state.writer_handle.persisted_laps_count(),
        active_lap_buffer_len: rt.active_lap_buffer_len,
        db_path: state.db_path.display().to_string(),
        snapshot: rt.snapshot,
    })
}

#[tauri::command]
pub fn start_mock_telemetry(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.mock_runner.lock().map_err(|e| e.to_string())?;
    if guard.as_ref().map(|r| r.is_running()).unwrap_or(false) {
        return Ok(());
    }
    let runner = MockSharedMemoryRunner::start(
        R3E_SHARED_MEMORY_NAME.to_string(),
        MockProfile::default(),
    )
    .map_err(|e| e.to_string())?;
    *guard = Some(runner);
    Ok(())
}

#[tauri::command]
pub fn stop_mock_telemetry(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.mock_runner.lock().map_err(|e| e.to_string())?;
    if let Some(mut runner) = guard.take() {
        runner.stop();
    }
    Ok(())
}

#[tauri::command]
pub fn list_sessions_cmd(state: State<'_, AppState>) -> Result<Vec<SessionSummary>, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    list_sessions(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_session_laps_cmd(
    state: State<'_, AppState>,
    session_id: i64,
) -> Result<Vec<LapSummary>, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    list_laps_for_session(&conn, session_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_combo_fuel_stats_cmd(
    state: State<'_, AppState>,
) -> Result<Vec<ComboFuelStatsSummary>, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    list_combo_fuel_stats(&conn).map_err(|e| e.to_string())
}
