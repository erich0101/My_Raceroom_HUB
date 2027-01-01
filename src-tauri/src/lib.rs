pub mod commands;
pub mod core;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

use crate::commands::export_cmd::{
    generate_ai_export_cmd, get_default_export_dir_cmd, get_lap_comparison_cmd,
    save_ai_export_files_cmd,
};
use crate::commands::hud_cmd::{
    apply_hud_window_click_through, emit_hud_state, export_reference_lap_json_cmd,
    get_audio_status_cmd, get_hud_state, load_reference_lap_json_cmd, reset_hud_layout_cmd,
    save_driver_avatar_cmd, save_hud_layout_cmd, save_pressure_window_cmd, set_audio_beeps_cmd,
    set_audio_mode_cmd,
    set_delta_reference_mode_cmd, set_engineer_voice_cmd, set_hud_edit_mode, set_hud_visibility,
    test_brake_beep_cmd,
    test_engineer_voice_cmd, toggle_edit_mode_internal, toggle_hud_edit_mode,
    toggle_hud_visibility, toggle_visibility_internal, HudRuntimeState, HUD_WINDOW_LABEL,
};
use crate::commands::setup_cmd::{
    assign_session_setup_cmd, clone_setup_cmd, create_setup_cmd, delete_setup_cmd,
    diff_setups_cmd, get_active_setup_cmd, list_setups_cmd, set_active_setup_cmd, update_setup_cmd,
};
use crate::commands::telemetry_cmd::{
    get_collector_status, list_combo_fuel_stats_cmd, list_session_laps_cmd, list_sessions_cmd,
    start_mock_telemetry, stop_mock_telemetry, AppState,
};
use crate::core::audio::audio_engine::AudioEngine;
use crate::core::audio::priority_queue::AudioMode;
use crate::core::db::batch_writer::BatchWriter;
use crate::core::db::connection::default_db_path;
use crate::core::hud::config::{default_hud_config_path, load_or_create_for_resolution};
use crate::core::hud::win32_overlay::{GlobalHotkeyListener, HotkeyAction};
use crate::core::telemetry::braking::GripConfigStore;
use crate::core::telemetry::collector::{CollectorState, LiveTelemetrySnapshot, TelemetryCollector};
use crate::core::telemetry::delta::DeltaReferenceStore;
use crate::core::telemetry::r3e_binding::R3E_SHARED_MEMORY_NAME;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetryFrameEvent {
    state: CollectorState,
    frames_read: u64,
    frames_rejected: u64,
    completed_laps_persisted: u64,
    active_lap_buffer_len: usize,
    snapshot: Option<LiveTelemetrySnapshot>,
    timestamp_ms: u64,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_path = default_db_path();
    let writer = BatchWriter::spawn(db_path.clone()).expect("Failed to initialize SQLite WAL writer");
    let writer_handle = writer.handle();
    let config_path = default_hud_config_path();
    let initial_cfg = load_or_create_for_resolution(&config_path, 1920, 1080)
        .expect("Failed to initialize HUD config.json");

    let delta_store = DeltaReferenceStore::new();
    let grip_config = GripConfigStore::new(
        initial_cfg.pressure_min_kpa,
        initial_cfg.pressure_max_kpa,
    );
    let active_setup_id = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let audio_engine = AudioEngine::spawn(
        AudioMode::from_config_str(&initial_cfg.audio_mode),
        initial_cfg.selected_voice.as_deref(),
    );
    let audio_handle = audio_engine.handle();
    audio_handle.set_beeps_enabled(initial_cfg.beeps_enabled);
    let collector = TelemetryCollector::spawn_with_services(
        R3E_SHARED_MEMORY_NAME,
        writer_handle.clone(),
        delta_store.clone(),
        grip_config.clone(),
        Arc::clone(&active_setup_id),
        Some(audio_handle.clone()),
    );

    let app_state = AppState {
        db_path,
        writer_handle,
        delta_store,
        grip_config,
        active_setup_id,
        hud: Mutex::new(HudRuntimeState {
            config_path,
            edit_mode: false,
            master_visible: true,
            monitor_width: 1920,
            monitor_height: 1080,
            config: initial_cfg,
            hotkey_warning: None,
        }),
        hotkeys: Mutex::new(None),
        audio_handle,
        audio_engine: Mutex::new(Some(audio_engine)),
        writer: Mutex::new(Some(writer)),
        collector: Mutex::new(Some(collector)),
        mock_runner: Mutex::new(None),
    };

    let broadcaster_stop = Arc::new(AtomicBool::new(false));
    let broadcaster_stop_exit = Arc::clone(&broadcaster_stop);

    let app = tauri::Builder::default()
        .manage(app_state)
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // Position & configure transparent click-through HUD overlay on primary monitor.
            let (mut width, mut height) = (1920u32, 1080u32);
            if let Some(hud_win) = app.get_webview_window(HUD_WINDOW_LABEL) {
                let monitor = hud_win
                    .primary_monitor()
                    .ok()
                    .flatten()
                    .or_else(|| hud_win.current_monitor().ok().flatten());
                if let Some(m) = monitor {
                    let pos = m.position();
                    let size = m.size();
                    width = size.width;
                    height = size.height;
                    let _ = hud_win.set_position(*pos);
                    let _ = hud_win.set_size(*size);
                }
                apply_hud_window_click_through(&app_handle, true);
            }

            {
                let state = app.state::<AppState>();
                let cfg_path = state.hud.lock().map(|g| g.config_path.clone()).ok();
                if let Some(path) = cfg_path {
                    if let Ok(loaded) = load_or_create_for_resolution(&path, width, height) {
                        if let Ok(mut guard) = state.hud.lock() {
                            guard.monitor_width = width;
                            guard.monitor_height = height;
                            guard.config = loaded;
                        }
                    }
                }
            }

            // Register OS-level global hotkeys: Ctrl+Shift+H (Edit Mode) & Ctrl+Shift+O (Visibility).
            let hk_app = app_handle.clone();
            let listener = GlobalHotkeyListener::spawn(move |action| {
                let state = hk_app.state::<AppState>();
                match action {
                    HotkeyAction::ToggleEditMode => {
                        let _ = toggle_edit_mode_internal(&hk_app, &state);
                    }
                    HotkeyAction::ToggleVisibility => {
                        let _ = toggle_visibility_internal(&hk_app, &state);
                    }
                }
            });
            let warning = listener.warning().map(ToString::to_string);
            {
                let state = app.state::<AppState>();
                if let Ok(mut guard) = state.hud.lock() {
                    guard.hotkey_warning = warning;
                }
                if let Ok(mut hk) = state.hotkeys.lock() {
                    *hk = Some(listener);
                }
                emit_hud_state(&app_handle, &state);
            }

            // Closing the main control panel closes the transparent overlay cleanly too.
            if let Some(main_win) = app.get_webview_window("main") {
                let exit_handle = app_handle.clone();
                main_win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { .. } = event {
                        exit_handle.exit(0);
                    }
                });
            }

            // Hot-Path IPC broadcaster (reads RAM snapshot only; zero SQLite queries).
            let bc_app = app_handle.clone();
            let bc_stop = Arc::clone(&broadcaster_stop);
            thread::Builder::new()
                .name("r3e-hud-broadcaster".to_string())
                .spawn(move || {
                    let mut last_frames_read: u64 = u64::MAX;
                    let mut last_state: Option<CollectorState> = None;
                    let start = std::time::Instant::now();

                    while !bc_stop.load(Ordering::Relaxed) {
                        let state = bc_app.state::<AppState>();
                        let rt = state
                            .collector
                            .lock()
                            .ok()
                            .and_then(|c| c.as_ref().map(|col| col.runtime_snapshot()))
                            .unwrap_or_default();

                        let is_active =
                            matches!(rt.state, CollectorState::OnTrack | CollectorState::Paused);
                        let changed = rt.frames_read != last_frames_read
                            || last_state != Some(rt.state);

                        if changed {
                            last_frames_read = rt.frames_read;
                            last_state = Some(rt.state);
                            let payload = TelemetryFrameEvent {
                                state: rt.state,
                                frames_read: rt.frames_read,
                                frames_rejected: rt.frames_rejected,
                                completed_laps_persisted: state
                                    .writer_handle
                                    .persisted_laps_count(),
                                active_lap_buffer_len: rt.active_lap_buffer_len,
                                snapshot: rt.snapshot,
                                timestamp_ms: start.elapsed().as_millis() as u64,
                            };
                            let _ = bc_app.emit("telemetry:frame", &payload);
                        }

                        if is_active {
                            thread::sleep(Duration::from_nanos(16_666_667));
                        } else {
                            thread::sleep(Duration::from_millis(250));
                        }
                    }
                })
                .expect("Failed to spawn HUD broadcaster thread");

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_collector_status,
            start_mock_telemetry,
            stop_mock_telemetry,
            list_sessions_cmd,
            list_session_laps_cmd,
            list_combo_fuel_stats_cmd,
            get_hud_state,
            set_hud_edit_mode,
            toggle_hud_edit_mode,
            set_hud_visibility,
            toggle_hud_visibility,
            save_hud_layout_cmd,
            save_pressure_window_cmd,
            save_driver_avatar_cmd,
            get_audio_status_cmd,
            set_audio_mode_cmd,
            set_audio_beeps_cmd,
            set_engineer_voice_cmd,
            test_brake_beep_cmd,
            test_engineer_voice_cmd,
            reset_hud_layout_cmd,
            set_delta_reference_mode_cmd,
            load_reference_lap_json_cmd,
            export_reference_lap_json_cmd,
            list_setups_cmd,
            create_setup_cmd,
            update_setup_cmd,
            delete_setup_cmd,
            clone_setup_cmd,
            diff_setups_cmd,
            set_active_setup_cmd,
            get_active_setup_cmd,
            assign_session_setup_cmd,
            get_lap_comparison_cmd,
            generate_ai_export_cmd,
            save_ai_export_files_cmd,
            get_default_export_dir_cmd,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |app_handle, event| {
        if let RunEvent::Exit = event {
            broadcaster_stop_exit.store(true, Ordering::Relaxed);
            let state = app_handle.state::<AppState>();
            state.shutdown();
        }
    });
}
