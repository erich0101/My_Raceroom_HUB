//! Tauri commands and helpers managing the transparent CMRT HUD overlay, click-through
//! mode, layout persistence, and Delta reference target selection.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::telemetry_cmd::AppState;
use crate::core::audio::audio_engine::AudioStatusDto;
use crate::core::audio::priority_queue::{AudioMode, AudioPriority};
use crate::core::db::connection::open_database;
use crate::core::db::repository::get_fastest_valid_lap_curve;
use crate::core::hud::config::{
    default_widgets_for_resolution, resolution_key, save_hud_config, HudConfigFile, WidgetsMap,
};
use crate::core::hud::win32_overlay::set_click_through;
use crate::core::telemetry::delta::{DeltaReferenceMode, ReferenceLapCurve};

pub const HUD_WINDOW_LABEL: &str = "hud";
pub const HUD_STATE_EVENT: &str = "hud:state";

pub struct HudRuntimeState {
    pub config_path: PathBuf,
    pub edit_mode: bool,
    pub master_visible: bool,
    pub monitor_width: u32,
    pub monitor_height: u32,
    pub config: HudConfigFile,
    pub hotkey_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudStateDto {
    pub edit_mode: bool,
    pub master_visible: bool,
    pub resolution: String,
    pub monitor_width: u32,
    pub monitor_height: u32,
    pub config: HudConfigFile,
    pub delta_reference_mode: DeltaReferenceMode,
    pub delta_reference_label: Option<String>,
    pub hotkey_warning: Option<String>,
}

impl HudRuntimeState {
    pub fn to_dto(&self, delta_mode: DeltaReferenceMode, delta_label: Option<String>) -> HudStateDto {
        HudStateDto {
            edit_mode: self.edit_mode,
            master_visible: self.master_visible,
            resolution: self.config.resolution.clone(),
            monitor_width: self.monitor_width,
            monitor_height: self.monitor_height,
            config: self.config.clone(),
            delta_reference_mode: delta_mode,
            delta_reference_label: delta_label,
            hotkey_warning: self.hotkey_warning.clone(),
        }
    }
}

pub fn apply_hud_window_click_through(app: &AppHandle, click_through: bool) {
    if let Some(win) = app.get_webview_window(HUD_WINDOW_LABEL) {
        if let Ok(hwnd) = win.hwnd() {
            set_click_through(hwnd.0 as isize, click_through);
        }
        let _ = win.set_ignore_cursor_events(click_through);
    }
}

pub fn emit_hud_state(app: &AppHandle, state: &AppState) {
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let Ok(guard) = state.hud.lock() else {
            return;
        };
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
}

pub fn set_edit_mode_internal(app: &AppHandle, state: &AppState, enable: bool) -> Result<HudStateDto, String> {
    let (dto, click_through) = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.edit_mode = enable;
        let click_through = !guard.edit_mode || !guard.master_visible;
        let (delta_mode, delta_label) = state.delta_store.active_label();
        (guard.to_dto(delta_mode, delta_label), click_through)
    };
    apply_hud_window_click_through(app, click_through);
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

pub fn toggle_edit_mode_internal(app: &AppHandle, state: &AppState) -> Result<HudStateDto, String> {
    let next = {
        let guard = state.hud.lock().map_err(|e| e.to_string())?;
        !guard.edit_mode
    };
    set_edit_mode_internal(app, state, next)
}

pub fn set_visibility_internal(app: &AppHandle, state: &AppState, visible: bool) -> Result<HudStateDto, String> {
    let (dto, click_through) = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.master_visible = visible;
        if !visible {
            guard.edit_mode = false;
        }
        let click_through = !guard.edit_mode || !guard.master_visible;
        let (delta_mode, delta_label) = state.delta_store.active_label();
        (guard.to_dto(delta_mode, delta_label), click_through)
    };
    apply_hud_window_click_through(app, click_through);
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

pub fn toggle_visibility_internal(app: &AppHandle, state: &AppState) -> Result<HudStateDto, String> {
    let next = {
        let guard = state.hud.lock().map_err(|e| e.to_string())?;
        !guard.master_visible
    };
    set_visibility_internal(app, state, next)
}

#[tauri::command]
pub fn get_hud_state(state: State<'_, AppState>) -> Result<HudStateDto, String> {
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let guard = state.hud.lock().map_err(|e| e.to_string())?;
    Ok(guard.to_dto(delta_mode, delta_label))
}

#[tauri::command]
pub fn set_hud_edit_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    enable: bool,
) -> Result<HudStateDto, String> {
    set_edit_mode_internal(&app, &state, enable)
}

#[tauri::command]
pub fn toggle_hud_edit_mode(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HudStateDto, String> {
    toggle_edit_mode_internal(&app, &state)
}

#[tauri::command]
pub fn set_hud_visibility(
    app: AppHandle,
    state: State<'_, AppState>,
    visible: bool,
) -> Result<HudStateDto, String> {
    set_visibility_internal(&app, &state, visible)
}

#[tauri::command]
pub fn toggle_hud_visibility(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HudStateDto, String> {
    toggle_visibility_internal(&app, &state)
}

#[tauri::command]
pub fn save_hud_layout_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    widgets: WidgetsMap,
    pressure_unit: Option<String>,
) -> Result<HudStateDto, String> {
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        let key = resolution_key(guard.monitor_width, guard.monitor_height);
        guard.config.resolution = key.clone();
        guard.config.widgets = widgets.clone();
        guard.config.profiles.insert(key, widgets);
        if let Some(unit) = pressure_unit {
            if unit == "psi" || unit == "bar" {
                guard.config.pressure_unit = unit;
            }
        }
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

#[tauri::command]
pub fn save_pressure_window_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    pressure_min_kpa: f32,
    pressure_max_kpa: f32,
) -> Result<HudStateDto, String> {
    if !pressure_min_kpa.is_finite() || !pressure_max_kpa.is_finite() {
        return Err("Los valores de presión deben ser numéricos finitos".to_string());
    }
    let lo = pressure_min_kpa.clamp(100.0, 260.0);
    let hi = pressure_max_kpa.clamp(lo + 4.0, 280.0);
    state.grip_config.set_pressure_window_kpa(lo, hi);

    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.config.pressure_min_kpa = lo;
        guard.config.pressure_max_kpa = hi;
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

#[tauri::command]
pub fn save_driver_avatar_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    avatar_data_url: Option<String>,
) -> Result<HudStateDto, String> {
    let cleaned = match avatar_data_url {
        Some(raw) => {
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                if !trimmed.starts_with("data:image/") {
                    return Err("Formato de imagen inválido (se esperaba PNG, JPG o WebP)".to_string());
                }
                if trimmed.len() > 700_000 {
                    return Err("La imagen es demasiado grande (máximo 500 KB codificada)".to_string());
                }
                Some(trimmed)
            }
        }
        None => None,
    };

    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.config.driver_avatar = cleaned;
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

#[tauri::command]
pub fn reset_hud_layout_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HudStateDto, String> {
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        let key = resolution_key(guard.monitor_width, guard.monitor_height);
        let defaults = default_widgets_for_resolution(guard.monitor_width, guard.monitor_height);
        guard.config.resolution = key.clone();
        guard.config.widgets = defaults.clone();
        guard.config.profiles.insert(key, defaults);
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

#[tauri::command]
pub fn set_delta_reference_mode_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: DeltaReferenceMode,
) -> Result<HudStateDto, String> {
    if mode == DeltaReferenceMode::HistoricalBest {
        // Query SQLite once OUTSIDE the 60 Hz Hot Path and cache the 5m curve in RAM.
        let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
        let latest_session: Option<(i32, i32, i32)> = match conn.query_row(
            "SELECT track_id, layout_id, car_id FROM sessions ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ) {
            Ok(v) => Some(v),
            Err(rusqlite::Error::QueryReturnedNoRows) => None,
            Err(e) => return Err(e.to_string()),
        };

        let curve = if let Some((track_id, layout_id, car_id)) = latest_session {
            get_fastest_valid_lap_curve(&conn, track_id, layout_id, car_id)
                .map_err(|e| e.to_string())?
        } else {
            None
        };
        state.delta_store.set_historical_best(curve);
    }

    state.delta_store.set_mode(mode);
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = state
        .hud
        .lock()
        .map_err(|e| e.to_string())?
        .to_dto(delta_mode, delta_label);
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

#[tauri::command]
pub fn load_reference_lap_json_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    json_content: String,
) -> Result<HudStateDto, String> {
    let curve: ReferenceLapCurve = serde_json::from_str(&json_content)
        .map_err(|e| format!("JSON de vuelta de referencia inválido: {e}"))?;
    curve.validate()?;
    state.delta_store.set_loaded_file(Some(curve));
    state.delta_store.set_mode(DeltaReferenceMode::LoadedFile);
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = state
        .hud
        .lock()
        .map_err(|e| e.to_string())?
        .to_dto(delta_mode, delta_label);
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(dto)
}

#[tauri::command]
pub fn export_reference_lap_json_cmd(state: State<'_, AppState>) -> Result<String, String> {
    let curve = state
        .delta_store
        .active_curve()
        .ok_or_else(|| "No hay una vuelta de referencia activa para exportar todavía".to_string())?;
    serde_json::to_string_pretty(&curve).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_audio_status_cmd(state: State<'_, AppState>) -> Result<AudioStatusDto, String> {
    Ok(state.audio_handle.status())
}

#[tauri::command]
pub fn set_audio_mode_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
) -> Result<AudioStatusDto, String> {
    let parsed = AudioMode::from_config_str(&mode);
    state.audio_handle.set_mode(parsed);
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.config.audio_mode = parsed.as_config_str().to_string();
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(state.audio_handle.status())
}

#[tauri::command]
pub fn set_audio_beeps_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<AudioStatusDto, String> {
    state.audio_handle.set_beeps_enabled(enabled);
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.config.beeps_enabled = enabled;
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(state.audio_handle.status())
}

#[tauri::command]
pub fn set_engineer_voice_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    voice_id: Option<String>,
) -> Result<AudioStatusDto, String> {
    let cleaned = voice_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    state.audio_handle.set_voice(cleaned.as_deref());
    let (delta_mode, delta_label) = state.delta_store.active_label();
    let dto = {
        let mut guard = state.hud.lock().map_err(|e| e.to_string())?;
        guard.config.selected_voice = cleaned;
        save_hud_config(&guard.config_path, &guard.config)?;
        guard.to_dto(delta_mode, delta_label)
    };
    let _ = app.emit(HUD_STATE_EVENT, &dto);
    Ok(state.audio_handle.status())
}

#[tauri::command]
pub fn test_brake_beep_cmd(state: State<'_, AppState>) -> Result<(), String> {
    state.audio_handle.submit_beep(800, 60, AudioPriority::Critical);
    Ok(())
}

#[tauri::command]
pub fn test_engineer_voice_cmd(
    state: State<'_, AppState>,
    text: Option<String>,
) -> Result<(), String> {
    let phrase = text
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Prueba de radio confirmada. Ingeniero de pista listo.".to_string());
    state
        .audio_handle
        .submit_speech(AudioPriority::Critical, "TEST", phrase);
    Ok(())
}

// Re-export Mutex to keep imports explicit where constructed.
pub type HudStateMutex = Mutex<HudRuntimeState>;
