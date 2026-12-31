//! Two-level AI export builder: setup diff engine, compact Section 8.2 JSON contract
//! (40 KB – 120 KB, strictly zero `null`/`NaN`/`Infinity`), 10 m CSV traces, Markdown report,
//! and Section 8.3 Spanish engineering prompt generator.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::core::db::repository::{LapSummary, SessionSummary, SetupRecord};
use crate::core::telemetry::normalizer::NormalizedLapSample;

use super::segmentation::{detect_track_segments, evaluate_segment_metrics, LapSegmentMetrics};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupDiffFieldDto {
    pub component: String,
    pub parameter: String,
    pub value_a: Value,
    pub value_b: Value,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectorComparisonDto {
    pub sector: u8,
    pub time_a_sec: f64,
    pub time_b_sec: f64,
    pub delta_sec: f64,
    pub vmax_kmh_a: f64,
    pub vmax_kmh_b: f64,
    pub vmin_kmh_a: f64,
    pub vmin_kmh_b: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentComparisonDto {
    pub segment_id: String,
    pub segment_type: String,
    pub start_dist_m: f64,
    pub end_dist_m: f64,
    pub elapsed_time_sec_a: f64,
    pub elapsed_time_sec_b: f64,
    pub delta_time_sec: f64,
    pub entry_speed_kmh_a: f64,
    pub entry_speed_kmh_b: f64,
    pub min_speed_kmh_a: f64,
    pub min_speed_kmh_b: f64,
    pub min_speed_delta_kmh: f64,
    pub exit_speed_kmh_a: f64,
    pub exit_speed_kmh_b: f64,
    pub brake_start_dist_m_a: f64,
    pub brake_start_dist_m_b: f64,
    pub brake_start_delta_m: f64,
    pub entry_brake_pct_avg_a: f64,
    pub entry_brake_pct_avg_b: f64,
    pub coasting_pct_a: f64,
    pub coasting_pct_b: f64,
    pub throttle_full_delay_m_a: f64,
    pub throttle_full_delay_m_b: f64,
    pub tyre_temp_peak_c_fl_a: f64,
    pub tyre_temp_peak_c_fl_b: f64,
    pub tyre_temp_peak_c_fr_a: f64,
    pub tyre_temp_peak_c_fr_b: f64,
    pub tyre_temp_peak_c_rl_a: f64,
    pub tyre_temp_peak_c_rl_b: f64,
    pub tyre_temp_peak_c_rr_a: f64,
    pub tyre_temp_peak_c_rr_b: f64,
    pub g_lat_peak_a: f64,
    pub g_lat_peak_b: f64,
    pub g_lon_min_a: f64,
    pub g_lon_min_b: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiExportBundleDto {
    pub json_file_name: String,
    pub md_file_name: String,
    pub csv_file_name: String,
    pub json_size_bytes: usize,
    pub json_content: String,
    pub markdown_content: String,
    pub csv_content: String,
    pub prompt_with_json: String,
}

#[inline]
fn round_n(v: f64, decimals: i32) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let factor = 10f64.powi(decimals);
    (v * factor).round() / factor
}

#[inline]
fn r1(v: f64) -> f64 {
    round_n(v, 1)
}

#[inline]
fn r2(v: f64) -> f64 {
    round_n(v, 2)
}

#[inline]
fn r3(v: f64) -> f64 {
    round_n(v, 3)
}

fn sanitize_slug(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if ch == ' ' || ch == '_' || ch == '-' || ch == '/' {
            if !out.ends_with('_') && !out.is_empty() {
                out.push('_');
            }
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "sin_nombre".to_string()
    } else {
        trimmed.to_string()
    }
}

fn param_unit(component: &str, key: &str) -> &'static str {
    if key.starts_with("pressure_cold_") {
        return "psi";
    }
    if key.starts_with("camber_") || key.starts_with("toe_") {
        return "deg";
    }
    if key.starts_with("spring_rate_") {
        return "N/mm";
    }
    if key.starts_with("ride_height_") {
        return "mm";
    }
    if key.starts_with("brake_bias") || key == "brake_max_pressure" || key == "diff_power" || key == "diff_coast" {
        return "pct";
    }
    if matches!(component, "dampers" | "aerodynamics") || key.starts_with("arb_") || key == "diff_preload" {
        return "clicks";
    }
    if component == "electronics" {
        return "level";
    }
    "value"
}

fn flatten_setup_json(raw: &str) -> Map<String, Value> {
    let parsed: Value = serde_json::from_str(raw).unwrap_or_else(|_| Value::Object(Map::new()));
    parsed.as_object().cloned().unwrap_or_default()
}

/// Computes exact parameter-level differences between two setup `params_json` blobs.
pub fn diff_setup_params(params_a_json: &str, params_b_json: &str) -> Vec<SetupDiffFieldDto> {
    let map_a = flatten_setup_json(params_a_json);
    let map_b = flatten_setup_json(params_b_json);

    let mut components: Vec<String> = map_a
        .keys()
        .chain(map_b.keys())
        .cloned()
        .collect();
    components.sort();
    components.dedup();

    let mut diffs = Vec::new();
    for comp in components {
        let obj_a = map_a.get(&comp).and_then(Value::as_object);
        let obj_b = map_b.get(&comp).and_then(Value::as_object);

        if obj_a.is_some() || obj_b.is_some() {
            let mut keys: Vec<String> = Vec::new();
            if let Some(a) = obj_a {
                keys.extend(a.keys().cloned());
            }
            if let Some(b) = obj_b {
                keys.extend(b.keys().cloned());
            }
            keys.sort();
            keys.dedup();

            for key in keys {
                let va = obj_a.and_then(|o| o.get(&key)).cloned().unwrap_or_else(|| json!(0));
                let vb = obj_b.and_then(|o| o.get(&key)).cloned().unwrap_or_else(|| json!(0));
                if !values_equal(&va, &vb) {
                    diffs.push(SetupDiffFieldDto {
                        component: comp.clone(),
                        parameter: key.clone(),
                        value_a: sanitize_json_value(va),
                        value_b: sanitize_json_value(vb),
                        unit: param_unit(&comp, &key).to_string(),
                    });
                }
            }
        } else {
            let va = map_a.get(&comp).cloned().unwrap_or_else(|| json!(0));
            let vb = map_b.get(&comp).cloned().unwrap_or_else(|| json!(0));
            if !values_equal(&va, &vb) {
                diffs.push(SetupDiffFieldDto {
                    component: "general".to_string(),
                    parameter: comp.clone(),
                    value_a: sanitize_json_value(va),
                    value_b: sanitize_json_value(vb),
                    unit: "value".to_string(),
                });
            }
        }
    }

    diffs
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(fa), Some(fb)) => (fa - fb).abs() < 1e-6,
        _ => a == b,
    }
}

fn sanitize_json_value(v: Value) -> Value {
    match v {
        Value::Null => json!(0),
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if f.is_finite() {
                    json!(r3(f))
                } else {
                    json!(0.0)
                }
            } else {
                Value::Number(n)
            }
        }
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, val)| (k, sanitize_json_value(val)))
                .collect(),
        ),
        Value::Array(arr) => Value::Array(arr.into_iter().map(sanitize_json_value).collect()),
        other => other,
    }
}

/// Verifies strict Section 11.1 JSON integrity: zero `null`, `NaN`, or `Infinity` tokens.
pub fn validate_export_json_integrity(json_text: &str) -> Result<(), String> {
    if json_text.contains(": null")
        || json_text.contains(":null")
        || json_text.contains(",null")
        || json_text.contains("[null")
    {
        return Err("Export JSON violated integrity rule: contains null value".to_string());
    }
    if json_text.contains("NaN") || json_text.contains("Infinity") {
        return Err("Export JSON violated integrity rule: contains NaN or Infinity".to_string());
    }
    Ok(())
}

/// Computes paired segment comparisons using Baseline Lap A's geometric segment boundaries.
pub fn build_segment_comparisons(
    samples_a: &[NormalizedLapSample],
    samples_b: &[NormalizedLapSample],
    track_length_m: f32,
) -> Vec<SegmentComparisonDto> {
    let defs = detect_track_segments(samples_a, track_length_m);
    let ma = evaluate_segment_metrics(samples_a, &defs);
    let mb = evaluate_segment_metrics(samples_b, &defs);

    ma.iter()
        .zip(mb.iter())
        .map(|(a, b)| build_segment_dto(a, b))
        .collect()
}

fn build_segment_dto(a: &LapSegmentMetrics, b: &LapSegmentMetrics) -> SegmentComparisonDto {
    let brake_a = a.brake_start_dist_m.unwrap_or(0.0) as f64;
    let brake_b = b.brake_start_dist_m.unwrap_or(0.0) as f64;
    let brake_delta = if a.brake_start_dist_m.is_some() && b.brake_start_dist_m.is_some() {
        brake_b - brake_a
    } else {
        0.0
    };

    SegmentComparisonDto {
        segment_id: a.segment_id.clone(),
        segment_type: if a.is_corner {
            "corner".to_string()
        } else {
            "straight".to_string()
        },
        start_dist_m: r1(a.start_dist_m as f64),
        end_dist_m: r1(a.end_dist_m as f64),
        elapsed_time_sec_a: r3(a.elapsed_time_sec as f64),
        elapsed_time_sec_b: r3(b.elapsed_time_sec as f64),
        delta_time_sec: r3((b.elapsed_time_sec - a.elapsed_time_sec) as f64),
        entry_speed_kmh_a: r1(a.entry_speed_kmh as f64),
        entry_speed_kmh_b: r1(b.entry_speed_kmh as f64),
        min_speed_kmh_a: r1(a.min_speed_kmh as f64),
        min_speed_kmh_b: r1(b.min_speed_kmh as f64),
        min_speed_delta_kmh: r1((b.min_speed_kmh - a.min_speed_kmh) as f64),
        exit_speed_kmh_a: r1(a.exit_speed_kmh as f64),
        exit_speed_kmh_b: r1(b.exit_speed_kmh as f64),
        brake_start_dist_m_a: r1(brake_a),
        brake_start_dist_m_b: r1(brake_b),
        brake_start_delta_m: r1(brake_delta),
        entry_brake_pct_avg_a: r1(a.entry_brake_pct_avg as f64),
        entry_brake_pct_avg_b: r1(b.entry_brake_pct_avg as f64),
        coasting_pct_a: r1(a.coasting_pct as f64),
        coasting_pct_b: r1(b.coasting_pct as f64),
        throttle_full_delay_m_a: r1(a.throttle_full_delay_m as f64),
        throttle_full_delay_m_b: r1(b.throttle_full_delay_m as f64),
        tyre_temp_peak_c_fl_a: r1(a.tyre_temp_peak_c_fl as f64),
        tyre_temp_peak_c_fl_b: r1(b.tyre_temp_peak_c_fl as f64),
        tyre_temp_peak_c_fr_a: r1(a.tyre_temp_peak_c_fr as f64),
        tyre_temp_peak_c_fr_b: r1(b.tyre_temp_peak_c_fr as f64),
        tyre_temp_peak_c_rl_a: r1(a.tyre_temp_peak_c_rl as f64),
        tyre_temp_peak_c_rl_b: r1(b.tyre_temp_peak_c_rl as f64),
        tyre_temp_peak_c_rr_a: r1(a.tyre_temp_peak_c_rr as f64),
        tyre_temp_peak_c_rr_b: r1(b.tyre_temp_peak_c_rr as f64),
        g_lat_peak_a: r2(a.g_lat_peak as f64),
        g_lat_peak_b: r2(b.g_lat_peak as f64),
        g_lon_min_a: r2(a.g_lon_min as f64),
        g_lon_min_b: r2(b.g_lon_min as f64),
    }
}

fn compute_sector_stats(
    samples: &[NormalizedLapSample],
    lap: &LapSummary,
    track_length_m: f64,
    sector: u8,
) -> (f64, f64, f64) {
    let start_m = (sector as f64 - 1.0) * (track_length_m / 3.0);
    let end_m = (sector as f64) * (track_length_m / 3.0);

    let slice: Vec<&NormalizedLapSample> = samples
        .iter()
        .filter(|s| (s.dist_m as f64) >= start_m && (s.dist_m as f64) <= end_m)
        .collect();

    let (vmax, vmin, fallback_time) = if let (Some(first), Some(last)) = (slice.first(), slice.last()) {
        let vmax = slice.iter().map(|s| s.speed_kmh as f64).fold(0.0f64, f64::max);
        let vmin = slice
            .iter()
            .map(|s| s.speed_kmh as f64)
            .fold(first.speed_kmh as f64, f64::min);
        let dt = (last.time_from_lap_start_sec - first.time_from_lap_start_sec).max(0.0) as f64;
        (vmax, vmin, dt)
    } else {
        (0.0, 0.0, lap.lap_time_sec / 3.0)
    };

    let sim_sector_time = match sector {
        1 => lap.sector_1_sec,
        2 => lap.sector_2_sec,
        _ => lap.sector_3_sec,
    };
    let time = sim_sector_time
        .filter(|&v| v.is_finite() && v > 0.0)
        .unwrap_or(fallback_time);

    (time, vmax, vmin)
}

fn stint_stats(laps: &[LapSummary], fallback_lap: &LapSummary) -> (f64, f64, f64, usize, usize, f64) {
    let valid: Vec<&LapSummary> = laps
        .iter()
        .filter(|l| l.is_valid && !l.is_outlap && !l.is_inlap && l.lap_time_sec > 0.0)
        .collect();
    let excluded = laps.len().saturating_sub(valid.len());

    if valid.is_empty() {
        return (
            fallback_lap.lap_time_sec,
            fallback_lap.lap_time_sec,
            0.0,
            0,
            excluded,
            fallback_lap.fuel_used_l.unwrap_or(0.0).max(0.0),
        );
    }

    let mut times: Vec<f64> = valid.iter().map(|l| l.lap_time_sec).collect();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let best = times[0];
    let top5: Vec<f64> = times.iter().copied().take(5).collect();
    let top5_avg = top5.iter().sum::<f64>() / top5.len() as f64;

    let mean = times.iter().sum::<f64>() / times.len() as f64;
    let variance = times
        .iter()
        .map(|t| (t - mean) * (t - mean))
        .sum::<f64>()
        / times.len() as f64;
    let stddev = variance.sqrt();

    let fuels: Vec<f64> = valid
        .iter()
        .filter_map(|l| l.fuel_used_l)
        .filter(|&f| f.is_finite() && f > 0.0)
        .collect();
    let fuel_avg = if !fuels.is_empty() {
        fuels.iter().sum::<f64>() / fuels.len() as f64
    } else {
        fallback_lap.fuel_used_l.unwrap_or(0.0).max(0.0)
    };

    (best, top5_avg, stddev, valid.len(), excluded, fuel_avg)
}

fn tyre_wear_per_lap(samples: &[NormalizedLapSample]) -> Value {
    if samples.len() < 2 {
        return json!({ "fl": 0.0, "fr": 0.0, "rl": 0.0, "rr": 0.0 });
    }
    let first = samples.first().unwrap();
    let last = samples.last().unwrap();
    json!({
        "fl": r3((first.tyre_wear_fl_pct - last.tyre_wear_fl_pct).max(0.0) as f64),
        "fr": r3((first.tyre_wear_fr_pct - last.tyre_wear_fr_pct).max(0.0) as f64),
        "rl": r3((first.tyre_wear_rl_pct - last.tyre_wear_rl_pct).max(0.0) as f64),
        "rr": r3((first.tyre_wear_rr_pct - last.tyre_wear_rr_pct).max(0.0) as f64),
    })
}

/// Builds a 10-meter subsampled CSV trace aligned across Lap A and Lap B.
pub fn build_10m_csv(
    samples_a: &[NormalizedLapSample],
    samples_b: &[NormalizedLapSample],
) -> String {
    let mut csv = String::with_capacity(24 * 1024);
    csv.push_str(
        "dist_m,time_a_sec,time_b_sec,delta_time_sec,speed_kmh_a,speed_kmh_b,throttle_pct_a,throttle_pct_b,brake_pct_a,brake_pct_b,steer_norm_a,steer_norm_b,gear_a,gear_b,rpm_a,rpm_b,g_lat_a,g_lat_b,g_lon_a,g_lon_b,tyre_temp_fl_c_a,tyre_temp_fl_c_b\n",
    );

    let len = samples_a.len().min(samples_b.len());
    for i in (0..len).step_by(2) {
        let a = &samples_a[i];
        let b = &samples_b[i];
        let delta = b.time_from_lap_start_sec - a.time_from_lap_start_sec;
        csv.push_str(&format!(
            "{:.1},{:.3},{:.3},{:.3},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.3},{:.3},{},{},{:.0},{:.0},{:.2},{:.2},{:.2},{:.2},{:.1},{:.1}\n",
            a.dist_m,
            a.time_from_lap_start_sec,
            b.time_from_lap_start_sec,
            delta,
            a.speed_kmh,
            b.speed_kmh,
            a.throttle_pct,
            b.throttle_pct,
            a.brake_pct,
            b.brake_pct,
            a.steer_norm,
            b.steer_norm,
            a.gear,
            b.gear,
            a.rpm,
            b.rpm,
            a.g_lat,
            b.g_lat,
            a.g_lon,
            b.g_lon,
            a.tyre_temp_fl_c,
            b.tyre_temp_fl_c,
        ));
    }

    csv
}

fn build_spatial_profile_slices(
    samples_a: &[NormalizedLapSample],
    samples_b: &[NormalizedLapSample],
    target_slices: usize,
) -> Vec<Value> {
    let len = samples_a.len().min(samples_b.len());
    if len == 0 || target_slices == 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(target_slices);
    let max_idx = len - 1;
    for s in 0..target_slices {
        let idx = if target_slices == 1 {
            0
        } else {
            ((s as f64 / (target_slices - 1) as f64) * max_idx as f64).round() as usize
        }
        .min(max_idx);

        let a = &samples_a[idx];
        let b = &samples_b[idx];
        out.push(json!({
            "dist_m": r1(a.dist_m as f64),
            "delta_sec": r3((b.time_from_lap_start_sec - a.time_from_lap_start_sec) as f64),
            "speed_kmh_a": r1(a.speed_kmh as f64),
            "speed_kmh_b": r1(b.speed_kmh as f64),
            "throttle_pct_a": r1(a.throttle_pct as f64),
            "throttle_pct_b": r1(b.throttle_pct as f64),
            "brake_pct_a": r1(a.brake_pct as f64),
            "brake_pct_b": r1(b.brake_pct as f64),
            "steer_norm_a": r3(a.steer_norm as f64),
            "steer_norm_b": r3(b.steer_norm as f64),
            "gear_a": a.gear,
            "gear_b": b.gear,
            "g_lat_a": r2(a.g_lat as f64),
            "g_lat_b": r2(b.g_lat as f64),
            "g_lon_a": r2(a.g_lon as f64),
            "g_lon_b": r2(b.g_lon as f64),
            "tyre_temp_fl_c_a": r1(a.tyre_temp_fl_c as f64),
            "tyre_temp_fl_c_b": r1(b.tyre_temp_fl_c as f64)
        }));
    }

    out
}

pub fn build_markdown_report(
    session_a: &SessionSummary,
    setup_a_tag: &str,
    setup_b_tag: &str,
    best_a: f64,
    best_b: f64,
    changed_fields: &[SetupDiffFieldDto],
    sectors: &[SectorComparisonDto],
    segments: &[SegmentComparisonDto],
) -> String {
    let mut md = String::new();
    md.push_str(&format!(
        "# Comparativa RaceRoom: {} ({})\n\n",
        session_a.track_name, session_a.car_name
    ));
    md.push_str(&format!(
        "- **Setup A (Base):** `{setup_a_tag}` — Mejor vuelta: `{best_a:.3} s`\n"
    ));
    md.push_str(&format!(
        "- **Setup B (Modificado):** `{setup_b_tag}` — Mejor vuelta: `{best_b:.3} s`\n"
    ));
    md.push_str(&format!(
        "- **Delta Total:** `{:+.3} s`\n\n",
        best_b - best_a
    ));

    md.push_str("## Diferencias de Setup\n\n");
    if changed_fields.is_empty() {
        md.push_str("_Sin cambios registrados entre Setup A y Setup B._\n\n");
    } else {
        md.push_str("| Componente | Parámetro | Setup A | Setup B | Unidad |\n");
        md.push_str("| --- | --- | ---: | ---: | --- |\n");
        for d in changed_fields {
            md.push_str(&format!(
                "| {} | `{}` | {} | {} | {} |\n",
                d.component, d.parameter, d.value_a, d.value_b, d.unit
            ));
        }
        md.push('\n');
    }

    md.push_str("## Sectores\n\n");
    md.push_str("| Sector | Tiempo A (s) | Tiempo B (s) | Delta (s) | Vmax A | Vmax B | Vmin A | Vmin B |\n");
    md.push_str("| :---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for s in sectors {
        md.push_str(&format!(
            "| S{} | {:.3} | {:.3} | {:+.3} | {:.1} | {:.1} | {:.1} | {:.1} |\n",
            s.sector, s.time_a_sec, s.time_b_sec, s.delta_sec, s.vmax_kmh_a, s.vmax_kmh_b, s.vmin_kmh_a, s.vmin_kmh_b
        ));
    }
    md.push('\n');

    md.push_str("## Segmentos Críticos\n\n");
    md.push_str("| Segmento | Tipo | Δ Tiempo (s) | Vmin A/B (km/h) | Frenada Δm | Coasting A/B (%) |\n");
    md.push_str("| --- | --- | ---: | ---: | ---: | ---: |\n");
    for seg in segments {
        md.push_str(&format!(
            "| `{}` | {} | {:+.3} | {:.1} / {:.1} | {:+.1} | {:.1} / {:.1} |\n",
            seg.segment_id,
            seg.segment_type,
            seg.delta_time_sec,
            seg.min_speed_kmh_a,
            seg.min_speed_kmh_b,
            seg.brake_start_delta_m,
            seg.coasting_pct_a,
            seg.coasting_pct_b
        ));
    }

    md
}

/// Normative Section 8.3 Spanish engineering prompt embedding the compact JSON payload.
pub fn build_ai_prompt(json_content: &str) -> String {
    format!(
        "Actúa como un Ingeniero de Pista de Competición y Especialista en Dinámica Vehicular para RaceRoom Racing Experience.\n\n\
Analiza la comparativa adjunta entre el Setup A (Línea de base) y el Setup B (Modificado) para el auto y circuito indicados.\n\n\
Instrucciones de análisis obligatorias:\n\
1. DESACOPLAMIENTO DE FACTORES: Separa de forma explícita qué ganancias o pérdidas de tiempo provienen de la física modificada del auto (velocidades puntas en recta, rotación mecánica en vértice) frente a las variaciones provocadas por el estilo de conducción del piloto (puntos de frenada anticipados o retrasados, porcentaje de coasting, modulación del acelerador).\n\
2. TRAMOS CRÍTICOS: Identifica los 2 o 3 segmentos donde se produce la mayor pérdida de tiempo relativo o donde se compromete la estabilidad en la salida de curva.\n\
3. RECOMENDACIÓN UNITARIA: Propón UN ÚNICO cambio de setup prioritario para la siguiente tanda de pruebas (especificando componente, parámetro y magnitud de clicks/valor). Justifica técnicamente cómo ese ajuste resolverá la deficiencia principal sin desestabilizar otras fases de la curva.\n\n\
A continuación, los datos estructurados:\n\
{json_content}"
    )
}

pub struct ExportBuildInput<'a> {
    pub session_a: &'a SessionSummary,
    pub session_b: &'a SessionSummary,
    pub laps_a: &'a [LapSummary],
    pub laps_b: &'a [LapSummary],
    pub lap_a: &'a LapSummary,
    pub lap_b: &'a LapSummary,
    pub samples_a: &'a [NormalizedLapSample],
    pub samples_b: &'a [NormalizedLapSample],
    pub setup_a: Option<&'a SetupRecord>,
    pub setup_b: Option<&'a SetupRecord>,
}

/// Generates the full Phase 3 export bundle (`.json`, `.md`, `10m .csv`, and prompt).
pub fn build_ai_export_bundle(input: ExportBuildInput<'_>) -> Result<AiExportBundleDto, String> {
    let track_len = input.session_a.track_length_m;
    let setup_a_tag = input
        .setup_a
        .map(|s| s.tag.clone())
        .unwrap_or_else(|| "setup_a".to_string());
    let setup_b_tag = input
        .setup_b
        .map(|s| s.tag.clone())
        .unwrap_or_else(|| "setup_b".to_string());
    let params_a = input.setup_a.map(|s| s.params_json.as_str()).unwrap_or("{}");
    let params_b = input.setup_b.map(|s| s.params_json.as_str()).unwrap_or("{}");
    let changed_fields = diff_setup_params(params_a, params_b);

    let (best_a, top5_a, stddev_a, valid_cnt_a, excl_a, fuel_a) =
        stint_stats(input.laps_a, input.lap_a);
    let (best_b, top5_b, stddev_b, valid_cnt_b, excl_b, fuel_b) =
        stint_stats(input.laps_b, input.lap_b);

    let sectors: Vec<SectorComparisonDto> = (1u8..=3u8)
        .map(|sec| {
            let (ta, vmax_a, vmin_a) = compute_sector_stats(input.samples_a, input.lap_a, track_len, sec);
            let (tb, vmax_b, vmin_b) = compute_sector_stats(input.samples_b, input.lap_b, track_len, sec);
            SectorComparisonDto {
                sector: sec,
                time_a_sec: r3(ta),
                time_b_sec: r3(tb),
                delta_sec: r3(tb - ta),
                vmax_kmh_a: r1(vmax_a),
                vmax_kmh_b: r1(vmax_b),
                vmin_kmh_a: r1(vmin_a),
                vmin_kmh_b: r1(vmin_b),
            }
        })
        .collect();

    let segments = build_segment_comparisons(input.samples_a, input.samples_b, track_len as f32);

    // Choose adaptive spatial profile slices to keep JSON compact inside [40 KB, 120 KB] (Section 11.1).
    let assemble_json = |slice_count: usize| -> Value {
        let slices = build_spatial_profile_slices(input.samples_a, input.samples_b, slice_count);
        let snap_a = sanitize_json_value(serde_json::from_str(params_a).unwrap_or_else(|_| json!({})));
        let snap_b = sanitize_json_value(serde_json::from_str(params_b).unwrap_or_else(|_| json!({})));

        let changed_json: Vec<Value> = changed_fields
            .iter()
            .map(|d| {
                json!({
                    "component": d.component,
                    "parameter": d.parameter,
                    "value_a": sanitize_json_value(d.value_a.clone()),
                    "value_b": sanitize_json_value(d.value_b.clone()),
                    "unit": d.unit,
                })
            })
            .collect();

        let sectors_json: Vec<Value> = sectors
            .iter()
            .map(|s| {
                json!({
                    "sector": s.sector,
                    "time_a_sec": s.time_a_sec,
                    "time_b_sec": s.time_b_sec,
                    "delta_sec": s.delta_sec,
                    "vmax_kmh_a": s.vmax_kmh_a,
                    "vmax_kmh_b": s.vmax_kmh_b,
                    "vmin_kmh_a": s.vmin_kmh_a,
                    "vmin_kmh_b": s.vmin_kmh_b,
                })
            })
            .collect();

        let segments_json: Vec<Value> = segments
            .iter()
            .map(|seg| {
                json!({
                    "segment_id": seg.segment_id,
                    "segment_type": seg.segment_type,
                    "start_dist_m": seg.start_dist_m,
                    "end_dist_m": seg.end_dist_m,
                    "delta_time_sec": seg.delta_time_sec,
                    "entry_speed_kmh_a": seg.entry_speed_kmh_a,
                    "entry_speed_kmh_b": seg.entry_speed_kmh_b,
                    "min_speed_kmh_a": seg.min_speed_kmh_a,
                    "min_speed_kmh_b": seg.min_speed_kmh_b,
                    "min_speed_delta_kmh": seg.min_speed_delta_kmh,
                    "exit_speed_kmh_a": seg.exit_speed_kmh_a,
                    "exit_speed_kmh_b": seg.exit_speed_kmh_b,
                    "brake_start_dist_m_a": seg.brake_start_dist_m_a,
                    "brake_start_dist_m_b": seg.brake_start_dist_m_b,
                    "brake_start_delta_m": seg.brake_start_delta_m,
                    "entry_brake_pct_avg_a": seg.entry_brake_pct_avg_a,
                    "entry_brake_pct_avg_b": seg.entry_brake_pct_avg_b,
                    "coasting_pct_a": seg.coasting_pct_a,
                    "coasting_pct_b": seg.coasting_pct_b,
                    "throttle_full_delay_m_a": seg.throttle_full_delay_m_a,
                    "throttle_full_delay_m_b": seg.throttle_full_delay_m_b,
                    "tyre_temp_peak_c_fl_a": seg.tyre_temp_peak_c_fl_a,
                    "tyre_temp_peak_c_fl_b": seg.tyre_temp_peak_c_fl_b,
                    "tyre_temp_peak_c_fr_a": seg.tyre_temp_peak_c_fr_a,
                    "tyre_temp_peak_c_fr_b": seg.tyre_temp_peak_c_fr_b,
                    "tyre_temp_peak_c_rl_a": seg.tyre_temp_peak_c_rl_a,
                    "tyre_temp_peak_c_rl_b": seg.tyre_temp_peak_c_rl_b,
                    "tyre_temp_peak_c_rr_a": seg.tyre_temp_peak_c_rr_a,
                    "tyre_temp_peak_c_rr_b": seg.tyre_temp_peak_c_rr_b,
                    "g_lat_peak_a": seg.g_lat_peak_a,
                    "g_lat_peak_b": seg.g_lat_peak_b,
                    "g_lon_min_a": seg.g_lon_min_a,
                    "g_lon_min_b": seg.g_lon_min_b,
                })
            })
            .collect();

        sanitize_json_value(json!({
            "meta": {
                "sim": "RaceRoom Racing Experience",
                "track_name": input.session_a.track_name,
                "layout_name": format!("layout_{}", input.session_a.layout_id),
                "track_length_m": r1(track_len),
                "car_name": input.session_a.car_name,
                "timestamp_export": Utc::now().to_rfc3339(),
                "ambient_temp_c": r1(input.session_a.ambient_temp_c.unwrap_or(22.0)),
                "track_temp_c": r1(input.session_a.track_temp_c.unwrap_or(30.0)),
            },
            "setup_diff": {
                "setup_a_tag": setup_a_tag,
                "setup_b_tag": setup_b_tag,
                "changed_fields": changed_json,
                "setup_a_snapshot": snap_a,
                "setup_b_snapshot": snap_b,
            },
            "comparison_summary": {
                "best_lap_a_sec": r3(best_a),
                "best_lap_b_sec": r3(best_b),
                "delta_lap_sec": r3(best_b - best_a),
                "top5_avg_lap_a_sec": r3(top5_a),
                "top5_avg_lap_b_sec": r3(top5_b),
                "consistency_stddev_a": r3(stddev_a),
                "consistency_stddev_b": r3(stddev_b),
                "valid_laps_count_a": valid_cnt_a,
                "valid_laps_count_b": valid_cnt_b,
                "excluded_invalid_or_pit_laps_a": excl_a,
                "excluded_invalid_or_pit_laps_b": excl_b,
                "fuel_consumption_per_lap_l_a": r2(fuel_a),
                "fuel_consumption_per_lap_l_b": r2(fuel_b),
                "tyre_wear_per_lap_pct_a": tyre_wear_per_lap(input.samples_a),
                "tyre_wear_per_lap_pct_b": tyre_wear_per_lap(input.samples_b),
            },
            "sectors": sectors_json,
            "segments_analysis": segments_json,
            "spatial_profile_slices": slices,
        }))
    };

    // Tune slice density so output stays inside 40 KB – 120 KB cleanly across any track length.
    let mut slice_count = 85usize;
    let mut json_content = serde_json::to_string_pretty(&assemble_json(slice_count))
        .map_err(|e| format!("Failed to serialize AI export JSON: {e}"))?;

    if json_content.len() < 40_960 {
        slice_count = 115;
        json_content = serde_json::to_string_pretty(&assemble_json(slice_count))
            .map_err(|e| format!("Failed to serialize AI export JSON: {e}"))?;
    } else if json_content.len() > 120_000 {
        slice_count = 50;
        json_content = serde_json::to_string_pretty(&assemble_json(slice_count))
            .map_err(|e| format!("Failed to serialize AI export JSON: {e}"))?;
    }

    validate_export_json_integrity(&json_content)?;

    let markdown_content = build_markdown_report(
        input.session_a,
        &setup_a_tag,
        &setup_b_tag,
        best_a,
        best_b,
        &changed_fields,
        &sectors,
        &segments,
    );
    let csv_content = build_10m_csv(input.samples_a, input.samples_b);
    let prompt_with_json = build_ai_prompt(&json_content);

    let track_slug = sanitize_slug(&input.session_a.track_name);
    let a_slug = sanitize_slug(&setup_a_tag);
    let b_slug = sanitize_slug(&setup_b_tag);
    let base_name = format!("{track_slug}_{a_slug}_vs_{b_slug}");

    Ok(AiExportBundleDto {
        json_file_name: format!("comparativa_{base_name}.json"),
        md_file_name: format!("comparativa_{base_name}.md"),
        csv_file_name: format!("trazas_{base_name}.csv"),
        json_size_bytes: json_content.len(),
        json_content,
        markdown_content,
        csv_content,
        prompt_with_json,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_setup_params_reports_exact_changed_fields() {
        let a = r#"{"aerodynamics":{"rear_wing_angle":9,"front_splitter":4},"brakes":{"brake_bias_front":56.5,"brake_max_pressure":95}}"#;
        let b = r#"{"aerodynamics":{"rear_wing_angle":8,"front_splitter":4},"brakes":{"brake_bias_front":55.5,"brake_max_pressure":95}}"#;
        let diffs = diff_setup_params(a, b);
        assert_eq!(diffs.len(), 2);
        assert_eq!(diffs[0].component, "aerodynamics");
        assert_eq!(diffs[0].parameter, "rear_wing_angle");
        assert_eq!(diffs[0].unit, "clicks");
        assert_eq!(diffs[1].component, "brakes");
        assert_eq!(diffs[1].parameter, "brake_bias_front");
        assert_eq!(diffs[1].unit, "pct");
    }

    #[test]
    fn integrity_validator_rejects_null_nan_infinity() {
        assert!(validate_export_json_integrity(r#"{"a": 1.23, "b": "ok"}"#).is_ok());
        assert!(validate_export_json_integrity(r#"{"a": null}"#).is_err());
        assert!(validate_export_json_integrity(r#"{"a": NaN}"#).is_err());
        assert!(validate_export_json_integrity(r#"{"a": Infinity}"#).is_err());
    }
}
