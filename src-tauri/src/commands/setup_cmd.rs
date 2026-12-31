//! Tauri commands for manual setup CRUD, one-click cloning, diffing, and session linking.

use std::sync::atomic::Ordering;

use serde::Deserialize;
use tauri::State;

use crate::commands::telemetry_cmd::AppState;
use crate::core::db::connection::open_database;
use crate::core::db::repository::{
    clone_setup, create_setup, delete_setup, get_session_by_id, get_setup_by_id, list_setups,
    update_session_metadata, update_setup, NewSetupRecord, SessionSummary, SetupRecord,
};
use crate::core::exporter::json_builder::{diff_setup_params, SetupDiffFieldDto};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSetupInput {
    pub car_id: i32,
    pub car_name: String,
    pub track_id: i32,
    pub track_name: String,
    pub tag: String,
    pub parent_setup_id: Option<i64>,
    pub notes: Option<String>,
    pub params_json: String,
}

#[tauri::command]
pub fn list_setups_cmd(
    state: State<'_, AppState>,
    car_id: Option<i32>,
    track_id: Option<i32>,
) -> Result<Vec<SetupRecord>, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    list_setups(&conn, car_id, track_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_setup_cmd(
    state: State<'_, AppState>,
    payload: CreateSetupInput,
) -> Result<SetupRecord, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    let id = create_setup(
        &conn,
        &NewSetupRecord {
            car_id: payload.car_id,
            car_name: payload.car_name,
            track_id: payload.track_id,
            track_name: payload.track_name,
            tag: payload.tag.trim().to_string(),
            parent_setup_id: payload.parent_setup_id,
            notes: payload.notes,
            params_json: payload.params_json,
        },
    )
    .map_err(|e| e.to_string())?;

    get_setup_by_id(&conn, id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Setup recién creado no encontrado".to_string())
}

#[tauri::command]
pub fn update_setup_cmd(
    state: State<'_, AppState>,
    id: i64,
    tag: String,
    notes: Option<String>,
    params_json: String,
) -> Result<SetupRecord, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    update_setup(&conn, id, tag.trim(), notes.as_deref(), &params_json)
        .map_err(|e| e.to_string())?;
    get_setup_by_id(&conn, id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Setup no encontrado".to_string())
}

#[tauri::command]
pub fn delete_setup_cmd(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    delete_setup(&conn, id).map_err(|e| e.to_string())?;
    if state.active_setup_id.load(Ordering::Relaxed) == id {
        state.active_setup_id.store(0, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn clone_setup_cmd(
    state: State<'_, AppState>,
    source_id: i64,
    new_tag: Option<String>,
) -> Result<SetupRecord, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    clone_setup(&conn, source_id, new_tag.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn diff_setups_cmd(
    state: State<'_, AppState>,
    setup_a_id: i64,
    setup_b_id: i64,
) -> Result<Vec<SetupDiffFieldDto>, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    let a = get_setup_by_id(&conn, setup_a_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Setup A no encontrado".to_string())?;
    let b = get_setup_by_id(&conn, setup_b_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Setup B no encontrado".to_string())?;
    Ok(diff_setup_params(&a.params_json, &b.params_json))
}

#[tauri::command]
pub fn set_active_setup_cmd(
    state: State<'_, AppState>,
    setup_id: Option<i64>,
) -> Result<Option<i64>, String> {
    let next = setup_id.unwrap_or(0).max(0);
    state.active_setup_id.store(next, Ordering::Relaxed);
    Ok((next > 0).then_some(next))
}

#[tauri::command]
pub fn get_active_setup_cmd(state: State<'_, AppState>) -> Result<Option<i64>, String> {
    let current = state.active_setup_id.load(Ordering::Relaxed);
    Ok((current > 0).then_some(current))
}

#[tauri::command]
pub fn assign_session_setup_cmd(
    state: State<'_, AppState>,
    session_id: i64,
    setup_id: Option<i64>,
    ambient_temp_c: Option<f32>,
    track_temp_c: Option<f32>,
    notes: Option<String>,
) -> Result<SessionSummary, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    update_session_metadata(
        &conn,
        session_id,
        setup_id,
        ambient_temp_c,
        track_temp_c,
        notes.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    get_session_by_id(&conn, session_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sesión no encontrada".to_string())
}
