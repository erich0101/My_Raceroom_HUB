//! Tauri commands for distance-synchronized lap comparison and two-level AI exports
//! (`.json`, `.md`, `10m .csv`, and Section 8.3 context prompt).

use std::path::PathBuf;

use serde::Serialize;
use tauri::State;

use crate::commands::telemetry_cmd::AppState;
use crate::core::db::connection::open_database;
use crate::core::db::repository::{
    get_lap_by_id, get_lap_samples, get_session_by_id, get_setup_by_id, list_laps_for_session,
    LapSummary, SessionSummary,
};
use crate::core::exporter::json_builder::{
    build_ai_export_bundle, build_segment_comparisons, AiExportBundleDto, ExportBuildInput,
    SegmentComparisonDto,
};
use crate::core::telemetry::normalizer::NormalizedLapSample;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LapComparisonResponse {
    pub session_a: SessionSummary,
    pub session_b: SessionSummary,
    pub lap_a: LapSummary,
    pub lap_b: LapSummary,
    pub samples_a: Vec<NormalizedLapSample>,
    pub samples_b: Vec<NormalizedLapSample>,
    pub delta_trace_sec: Vec<f32>,
    pub segments: Vec<SegmentComparisonDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedExportPathsDto {
    pub export_dir: String,
    pub json_path: String,
    pub md_path: String,
    pub csv_path: String,
    pub json_size_bytes: usize,
}

fn default_export_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Documents").join("R3ETelemetryExports")
}

#[tauri::command]
pub fn get_lap_comparison_cmd(
    state: State<'_, AppState>,
    lap_a_id: i64,
    lap_b_id: i64,
) -> Result<LapComparisonResponse, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    let lap_a = get_lap_by_id(&conn, lap_a_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Vuelta A no encontrada".to_string())?;
    let lap_b = get_lap_by_id(&conn, lap_b_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Vuelta B no encontrada".to_string())?;

    let session_a = get_session_by_id(&conn, lap_a.session_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sesión A no encontrada".to_string())?;
    let session_b = get_session_by_id(&conn, lap_b.session_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sesión B no encontrada".to_string())?;

    let samples_a = get_lap_samples(&conn, lap_a_id).map_err(|e| e.to_string())?;
    let samples_b = get_lap_samples(&conn, lap_b_id).map_err(|e| e.to_string())?;

    let len = samples_a.len().min(samples_b.len());
    let delta_trace_sec: Vec<f32> = (0..len)
        .map(|i| samples_b[i].time_from_lap_start_sec - samples_a[i].time_from_lap_start_sec)
        .collect();

    let segments =
        build_segment_comparisons(&samples_a, &samples_b, session_a.track_length_m as f32);

    Ok(LapComparisonResponse {
        session_a,
        session_b,
        lap_a,
        lap_b,
        samples_a,
        samples_b,
        delta_trace_sec,
        segments,
    })
}

fn load_export_bundle(
    state: &AppState,
    lap_a_id: i64,
    lap_b_id: i64,
    setup_a_id: Option<i64>,
    setup_b_id: Option<i64>,
) -> Result<AiExportBundleDto, String> {
    let conn = open_database(&state.db_path).map_err(|e| e.to_string())?;
    let lap_a = get_lap_by_id(&conn, lap_a_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Vuelta A no encontrada".to_string())?;
    let lap_b = get_lap_by_id(&conn, lap_b_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Vuelta B no encontrada".to_string())?;

    let session_a = get_session_by_id(&conn, lap_a.session_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sesión A no encontrada".to_string())?;
    let session_b = get_session_by_id(&conn, lap_b.session_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sesión B no encontrada".to_string())?;

    let laps_a = list_laps_for_session(&conn, session_a.id).map_err(|e| e.to_string())?;
    let laps_b = list_laps_for_session(&conn, session_b.id).map_err(|e| e.to_string())?;

    let samples_a = get_lap_samples(&conn, lap_a_id).map_err(|e| e.to_string())?;
    let samples_b = get_lap_samples(&conn, lap_b_id).map_err(|e| e.to_string())?;

    let eff_setup_a_id = setup_a_id.or(session_a.setup_id);
    let eff_setup_b_id = setup_b_id.or(session_b.setup_id);

    let setup_a = match eff_setup_a_id {
        Some(id) => get_setup_by_id(&conn, id).map_err(|e| e.to_string())?,
        None => None,
    };
    let setup_b = match eff_setup_b_id {
        Some(id) => get_setup_by_id(&conn, id).map_err(|e| e.to_string())?,
        None => None,
    };

    build_ai_export_bundle(ExportBuildInput {
        session_a: &session_a,
        session_b: &session_b,
        laps_a: &laps_a,
        laps_b: &laps_b,
        lap_a: &lap_a,
        lap_b: &lap_b,
        samples_a: &samples_a,
        samples_b: &samples_b,
        setup_a: setup_a.as_ref(),
        setup_b: setup_b.as_ref(),
    })
}

#[tauri::command]
pub fn generate_ai_export_cmd(
    state: State<'_, AppState>,
    lap_a_id: i64,
    lap_b_id: i64,
    setup_a_id: Option<i64>,
    setup_b_id: Option<i64>,
) -> Result<AiExportBundleDto, String> {
    load_export_bundle(&state, lap_a_id, lap_b_id, setup_a_id, setup_b_id)
}

#[tauri::command]
pub fn save_ai_export_files_cmd(
    state: State<'_, AppState>,
    lap_a_id: i64,
    lap_b_id: i64,
    setup_a_id: Option<i64>,
    setup_b_id: Option<i64>,
    output_dir: Option<String>,
) -> Result<SavedExportPathsDto, String> {
    let bundle = load_export_bundle(&state, lap_a_id, lap_b_id, setup_a_id, setup_b_id)?;
    let dir = output_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_export_dir);

    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("No se pudo crear carpeta '{}': {e}", dir.display()))?;

    let json_path = dir.join(&bundle.json_file_name);
    let md_path = dir.join(&bundle.md_file_name);
    let csv_path = dir.join(&bundle.csv_file_name);

    std::fs::write(&json_path, &bundle.json_content)
        .map_err(|e| format!("Error guardando JSON: {e}"))?;
    std::fs::write(&md_path, &bundle.markdown_content)
        .map_err(|e| format!("Error guardando MD: {e}"))?;
    std::fs::write(&csv_path, &bundle.csv_content)
        .map_err(|e| format!("Error guardando CSV: {e}"))?;

    Ok(SavedExportPathsDto {
        export_dir: dir.display().to_string(),
        json_path: json_path.display().to_string(),
        md_path: md_path.display().to_string(),
        csv_path: csv_path.display().to_string(),
        json_size_bytes: bundle.json_size_bytes,
    })
}

#[tauri::command]
pub fn get_default_export_dir_cmd() -> String {
    default_export_dir().display().to_string()
}
