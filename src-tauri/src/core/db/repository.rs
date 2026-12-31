//! Transactional SQLite repository for sessions, laps, and 5m-normalized `lap_samples`.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::core::telemetry::delta::ReferenceLapCurve;
use crate::core::telemetry::normalizer::NormalizedLapSample;

use super::connection::DbError;

#[derive(Debug, Clone)]
pub struct NewSessionRecord {
    pub track_id: i32,
    pub track_name: String,
    pub layout_id: i32,
    pub track_length_m: f32,
    pub car_id: i32,
    pub car_name: String,
    pub session_type: String,
    pub ambient_temp_c: Option<f32>,
    pub track_temp_c: Option<f32>,
    pub setup_id: Option<i64>,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupRecord {
    pub id: i64,
    pub car_id: i32,
    pub car_name: String,
    pub track_id: i32,
    pub track_name: String,
    pub tag: String,
    pub parent_setup_id: Option<i64>,
    pub notes: Option<String>,
    pub params_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewSetupRecord {
    pub car_id: i32,
    pub car_name: String,
    pub track_id: i32,
    pub track_name: String,
    pub tag: String,
    pub parent_setup_id: Option<i64>,
    pub notes: Option<String>,
    pub params_json: String,
}

#[derive(Debug, Clone)]
pub struct NewSegmentCacheRow {
    pub segment_index: i32,
    pub start_dist_m: f32,
    pub end_dist_m: f32,
    pub elapsed_time_sec: f32,
    pub entry_speed_kmh: f32,
    pub min_speed_kmh: f32,
    pub exit_speed_kmh: f32,
    pub brake_start_dist_m: Option<f32>,
    pub throttle_full_dist_m: Option<f32>,
    pub coasting_time_sec: f32,
    pub avg_tyre_temp_c: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedSegmentRow {
    pub id: i64,
    pub lap_id: i64,
    pub segment_index: i32,
    pub start_dist_m: f64,
    pub end_dist_m: f64,
    pub elapsed_time_sec: f64,
    pub entry_speed_kmh: f64,
    pub min_speed_kmh: f64,
    pub exit_speed_kmh: f64,
    pub brake_start_dist_m: Option<f64>,
    pub throttle_full_dist_m: Option<f64>,
    pub coasting_time_sec: f64,
    pub avg_tyre_temp_c: f64,
}

#[derive(Debug, Clone)]
pub struct NewLapRecord {
    pub session_id: i64,
    pub lap_number: i32,
    pub lap_time_sec: f32,
    pub sector_1_sec: Option<f32>,
    pub sector_2_sec: Option<f32>,
    pub sector_3_sec: Option<f32>,
    pub is_valid: bool,
    pub is_outlap: bool,
    pub is_inlap: bool,
    pub fuel_start_l: Option<f32>,
    pub fuel_used_l: Option<f32>,
    pub max_speed_kmh: Option<f32>,
    pub min_speed_kmh: Option<f32>,
    pub avg_speed_kmh: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: i64,
    pub sim: String,
    pub track_id: i32,
    pub track_name: String,
    pub layout_id: i32,
    pub track_length_m: f64,
    pub car_id: i32,
    pub car_name: String,
    pub session_type: String,
    pub ambient_temp_c: Option<f64>,
    pub track_temp_c: Option<f64>,
    pub setup_id: Option<i64>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub lap_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LapSummary {
    pub id: i64,
    pub session_id: i64,
    pub lap_number: i32,
    pub lap_time_sec: f64,
    pub sector_1_sec: Option<f64>,
    pub sector_2_sec: Option<f64>,
    pub sector_3_sec: Option<f64>,
    pub is_valid: bool,
    pub is_outlap: bool,
    pub is_inlap: bool,
    pub fuel_start_l: Option<f64>,
    pub fuel_used_l: Option<f64>,
    pub max_speed_kmh: Option<f64>,
    pub min_speed_kmh: Option<f64>,
    pub avg_speed_kmh: Option<f64>,
    pub sample_count: i64,
    pub created_at: String,
}

pub fn create_session(conn: &Connection, rec: &NewSessionRecord) -> Result<i64, DbError> {
    conn.execute(
        r#"
        INSERT INTO sessions (
            sim, track_id, track_name, layout_id, track_length_m,
            car_id, car_name, session_type, ambient_temp_c, track_temp_c, setup_id, started_at
        ) VALUES ('RaceRoom', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        "#,
        params![
            rec.track_id,
            rec.track_name,
            rec.layout_id,
            rec.track_length_m as f64,
            rec.car_id,
            rec.car_name,
            rec.session_type,
            rec.ambient_temp_c.map(|v| v as f64),
            rec.track_temp_c.map(|v| v as f64),
            rec.setup_id,
            rec.started_at,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_session_metadata(
    conn: &Connection,
    session_id: i64,
    setup_id: Option<i64>,
    ambient_temp_c: Option<f32>,
    track_temp_c: Option<f32>,
    notes: Option<&str>,
) -> Result<(), DbError> {
    conn.execute(
        r#"
        UPDATE sessions
        SET setup_id = ?1,
            ambient_temp_c = COALESCE(?2, ambient_temp_c),
            track_temp_c = COALESCE(?3, track_temp_c),
            notes = COALESCE(?4, notes)
        WHERE id = ?5
        "#,
        params![
            setup_id,
            ambient_temp_c.map(|v| v as f64),
            track_temp_c.map(|v| v as f64),
            notes,
            session_id,
        ],
    )?;
    Ok(())
}

pub fn end_session(conn: &Connection, session_id: i64, ended_at: &str) -> Result<(), DbError> {
    conn.execute(
        "UPDATE sessions SET ended_at = ?1 WHERE id = ?2",
        params![ended_at, session_id],
    )?;
    Ok(())
}

/// Inserts a lap header and all normalized 5m `lap_samples` inside one atomic transaction.
pub fn insert_lap_with_samples(
    conn: &mut Connection,
    lap: &NewLapRecord,
    samples: &[NormalizedLapSample],
) -> Result<i64, DbError> {
    let tx = conn.transaction()?;

    tx.execute(
        r#"
        INSERT INTO laps (
            session_id, lap_number, lap_time_sec,
            sector_1_sec, sector_2_sec, sector_3_sec,
            is_valid, is_outlap, is_inlap,
            fuel_start_l, fuel_used_l,
            max_speed_kmh, min_speed_kmh, avg_speed_kmh
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        "#,
        params![
            lap.session_id,
            lap.lap_number,
            lap.lap_time_sec as f64,
            lap.sector_1_sec.map(|v| v as f64),
            lap.sector_2_sec.map(|v| v as f64),
            lap.sector_3_sec.map(|v| v as f64),
            if lap.is_valid { 1 } else { 0 },
            if lap.is_outlap { 1 } else { 0 },
            if lap.is_inlap { 1 } else { 0 },
            lap.fuel_start_l.map(|v| v as f64),
            lap.fuel_used_l.map(|v| v as f64),
            lap.max_speed_kmh.map(|v| v as f64),
            lap.min_speed_kmh.map(|v| v as f64),
            lap.avg_speed_kmh.map(|v| v as f64),
        ],
    )?;

    let lap_id = tx.last_insert_rowid();

    {
        let mut stmt = tx.prepare_cached(
            r#"
            INSERT INTO lap_samples (
                lap_id, dist_m, time_from_lap_start_sec, speed_kmh,
                throttle_pct, brake_pct, clutch_pct, steer_norm,
                gear, rpm, g_lat, g_lon,
                tyre_temp_fl_c, tyre_temp_fr_c, tyre_temp_rl_c, tyre_temp_rr_c,
                tyre_wear_fl_pct, tyre_wear_fr_pct, tyre_wear_rl_pct, tyre_wear_rr_pct,
                brake_temp_fl_c, brake_temp_fr_c, brake_temp_rl_c, brake_temp_rr_c
            ) VALUES (
                ?1, ?2, ?3, ?4,
                ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12,
                ?13, ?14, ?15, ?16,
                ?17, ?18, ?19, ?20,
                ?21, ?22, ?23, ?24
            )
            "#,
        )?;

        for s in samples {
            stmt.execute(params![
                lap_id,
                s.dist_m as f64,
                s.time_from_lap_start_sec as f64,
                s.speed_kmh as f64,
                s.throttle_pct as f64,
                s.brake_pct as f64,
                s.clutch_pct as f64,
                s.steer_norm as f64,
                s.gear,
                s.rpm as f64,
                s.g_lat as f64,
                s.g_lon as f64,
                s.tyre_temp_fl_c as f64,
                s.tyre_temp_fr_c as f64,
                s.tyre_temp_rl_c as f64,
                s.tyre_temp_rr_c as f64,
                s.tyre_wear_fl_pct as f64,
                s.tyre_wear_fr_pct as f64,
                s.tyre_wear_rl_pct as f64,
                s.tyre_wear_rr_pct as f64,
                s.brake_temp_fl_c as f64,
                s.brake_temp_fr_c as f64,
                s.brake_temp_rl_c as f64,
                s.brake_temp_rr_c as f64,
            ])?;
        }
    }

    tx.commit()?;
    Ok(lap_id)
}

pub fn list_sessions(conn: &Connection) -> Result<Vec<SessionSummary>, DbError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            s.id, s.sim, s.track_id, s.track_name, s.layout_id, s.track_length_m,
            s.car_id, s.car_name, s.session_type, s.ambient_temp_c, s.track_temp_c,
            s.setup_id, s.started_at, s.ended_at,
            COUNT(l.id) AS lap_count
        FROM sessions s
        LEFT JOIN laps l ON l.session_id = s.id
        GROUP BY s.id
        ORDER BY s.id DESC
        "#,
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(SessionSummary {
            id: row.get(0)?,
            sim: row.get(1)?,
            track_id: row.get(2)?,
            track_name: row.get(3)?,
            layout_id: row.get(4)?,
            track_length_m: row.get(5)?,
            car_id: row.get(6)?,
            car_name: row.get(7)?,
            session_type: row.get(8)?,
            ambient_temp_c: row.get(9)?,
            track_temp_c: row.get(10)?,
            setup_id: row.get(11)?,
            started_at: row.get(12)?,
            ended_at: row.get(13)?,
            lap_count: row.get(14)?,
        })
    })?;

    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_laps_for_session(
    conn: &Connection,
    session_id: i64,
) -> Result<Vec<LapSummary>, DbError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            l.id, l.session_id, l.lap_number, l.lap_time_sec,
            l.sector_1_sec, l.sector_2_sec, l.sector_3_sec,
            l.is_valid, l.is_outlap, l.is_inlap,
            l.fuel_start_l, l.fuel_used_l,
            l.max_speed_kmh, l.min_speed_kmh, l.avg_speed_kmh,
            COUNT(ls.dist_m) AS sample_count,
            l.created_at
        FROM laps l
        LEFT JOIN lap_samples ls ON ls.lap_id = l.id
        WHERE l.session_id = ?1
        GROUP BY l.id
        ORDER BY l.id ASC
        "#,
    )?;

    let rows = stmt.query_map(params![session_id], |row| {
        Ok(LapSummary {
            id: row.get(0)?,
            session_id: row.get(1)?,
            lap_number: row.get(2)?,
            lap_time_sec: row.get(3)?,
            sector_1_sec: row.get(4)?,
            sector_2_sec: row.get(5)?,
            sector_3_sec: row.get(6)?,
            is_valid: row.get::<_, i64>(7)? != 0,
            is_outlap: row.get::<_, i64>(8)? != 0,
            is_inlap: row.get::<_, i64>(9)? != 0,
            fuel_start_l: row.get(10)?,
            fuel_used_l: row.get(11)?,
            max_speed_kmh: row.get(12)?,
            min_speed_kmh: row.get(13)?,
            avg_speed_kmh: row.get(14)?,
            sample_count: row.get(15)?,
            created_at: row.get(16)?,
        })
    })?;

    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_lap_samples(
    conn: &Connection,
    lap_id: i64,
) -> Result<Vec<NormalizedLapSample>, DbError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            dist_m, time_from_lap_start_sec, speed_kmh,
            throttle_pct, brake_pct, clutch_pct, steer_norm,
            gear, rpm, g_lat, g_lon,
            tyre_temp_fl_c, tyre_temp_fr_c, tyre_temp_rl_c, tyre_temp_rr_c,
            tyre_wear_fl_pct, tyre_wear_fr_pct, tyre_wear_rl_pct, tyre_wear_rr_pct,
            brake_temp_fl_c, brake_temp_fr_c, brake_temp_rl_c, brake_temp_rr_c
        FROM lap_samples
        WHERE lap_id = ?1
        ORDER BY dist_m ASC
        "#,
    )?;

    let rows = stmt.query_map(params![lap_id], |row| {
        Ok(NormalizedLapSample {
            dist_m: row.get::<_, f64>(0)? as f32,
            time_from_lap_start_sec: row.get::<_, f64>(1)? as f32,
            speed_kmh: row.get::<_, f64>(2)? as f32,
            throttle_pct: row.get::<_, f64>(3)? as f32,
            brake_pct: row.get::<_, f64>(4)? as f32,
            clutch_pct: row.get::<_, f64>(5)? as f32,
            steer_norm: row.get::<_, f64>(6)? as f32,
            gear: row.get(7)?,
            rpm: row.get::<_, f64>(8)? as f32,
            g_lat: row.get::<_, f64>(9)? as f32,
            g_lon: row.get::<_, f64>(10)? as f32,
            tyre_temp_fl_c: row.get::<_, f64>(11)? as f32,
            tyre_temp_fr_c: row.get::<_, f64>(12)? as f32,
            tyre_temp_rl_c: row.get::<_, f64>(13)? as f32,
            tyre_temp_rr_c: row.get::<_, f64>(14)? as f32,
            tyre_wear_fl_pct: row.get::<_, f64>(15)? as f32,
            tyre_wear_fr_pct: row.get::<_, f64>(16)? as f32,
            tyre_wear_rl_pct: row.get::<_, f64>(17)? as f32,
            tyre_wear_rr_pct: row.get::<_, f64>(18)? as f32,
            brake_temp_fl_c: row.get::<_, f64>(19)? as f32,
            brake_temp_fr_c: row.get::<_, f64>(20)? as f32,
            brake_temp_rl_c: row.get::<_, f64>(21)? as f32,
            brake_temp_rr_c: row.get::<_, f64>(22)? as f32,
        })
    })?;

    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Loads the fastest valid, non-outlap, non-inlap 5m reference curve for a car/track/layout
/// from SQLite. Intended strictly for one-shot UI/command calls OUTSIDE the 60 Hz Hot Path.
pub fn get_fastest_valid_lap_curve(
    conn: &Connection,
    track_id: i32,
    layout_id: i32,
    car_id: i32,
) -> Result<Option<ReferenceLapCurve>, DbError> {
    let row: Option<(i64, i32, f64, f64)> = match conn.query_row(
        r#"
        SELECT l.id, l.lap_number, l.lap_time_sec, s.track_length_m
        FROM laps l
        INNER JOIN sessions s ON s.id = l.session_id
        WHERE s.track_id = ?1
          AND s.layout_id = ?2
          AND s.car_id = ?3
          AND l.is_valid = 1
          AND l.is_outlap = 0
          AND l.is_inlap = 0
          AND l.lap_time_sec > 0.0
        ORDER BY l.lap_time_sec ASC
        LIMIT 1
        "#,
        params![track_id, layout_id, car_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ) {
        Ok(v) => Some(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(DbError::Sqlite(e)),
    };

    let Some((lap_id, lap_number, lap_time_sec, track_length_m)) = row else {
        return Ok(None);
    };

    let samples = get_lap_samples(conn, lap_id)?;
    let label = format!("Récord V{lap_number} ({lap_time_sec:.3}s)");
    Ok(ReferenceLapCurve::from_normalized_samples(
        label,
        lap_time_sec as f32,
        track_length_m as f32,
        &samples,
    ))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComboFuelPaceSeed {
    pub clean_lap_count: u32,
    pub avg_fuel_per_lap_l: Option<f32>,
    pub max_fuel_per_lap_l: Option<f32>,
    pub avg_lap_time_sec: Option<f32>,
    pub best_lap_time_sec: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComboFuelStatsSummary {
    pub track_id: i32,
    pub track_name: String,
    pub layout_id: i32,
    pub track_length_m: f64,
    pub car_id: i32,
    pub car_name: String,
    pub clean_lap_count: u32,
    pub avg_fuel_per_lap_l: Option<f64>,
    pub max_fuel_per_lap_l: Option<f64>,
    pub avg_lap_time_sec: Option<f64>,
    pub best_lap_time_sec: Option<f64>,
}

/// Queries clean-lap historical fuel consumption and pace averages for a `(track, layout, car)`
/// combination. Intended strictly for Cold-Path seeding or one-shot UI commands.
pub fn get_combo_fuel_pace_seed(
    conn: &Connection,
    track_id: i32,
    layout_id: i32,
    car_id: i32,
) -> Result<ComboFuelPaceSeed, DbError> {
    let seed = conn.query_row(
        r#"
        SELECT
            COUNT(l.id),
            AVG(CASE WHEN l.fuel_used_l > 0.05 THEN l.fuel_used_l ELSE NULL END),
            MAX(CASE WHEN l.fuel_used_l > 0.05 THEN l.fuel_used_l ELSE NULL END),
            AVG(CASE WHEN l.lap_time_sec > 1.0 THEN l.lap_time_sec ELSE NULL END),
            MIN(CASE WHEN l.lap_time_sec > 1.0 THEN l.lap_time_sec ELSE NULL END)
        FROM laps l
        INNER JOIN sessions s ON s.id = l.session_id
        WHERE s.track_id = ?1
          AND s.layout_id = ?2
          AND s.car_id = ?3
          AND l.is_valid = 1
          AND l.is_outlap = 0
          AND l.is_inlap = 0
        "#,
        params![track_id, layout_id, car_id],
        |row| {
            let count: i64 = row.get(0)?;
            let avg_fuel: Option<f64> = row.get(1)?;
            let max_fuel: Option<f64> = row.get(2)?;
            let avg_time: Option<f64> = row.get(3)?;
            let best_time: Option<f64> = row.get(4)?;
            Ok(ComboFuelPaceSeed {
                clean_lap_count: count.max(0) as u32,
                avg_fuel_per_lap_l: avg_fuel.map(|v| v as f32),
                max_fuel_per_lap_l: max_fuel.map(|v| v as f32),
                avg_lap_time_sec: avg_time.map(|v| v as f32),
                best_lap_time_sec: best_time.map(|v| v as f32),
            })
        },
    )?;
    Ok(seed)
}

/// Lists historical clean-lap fuel and pace statistics grouped by `(track_id, layout_id, car_id)`
/// for the Dashboard Pre-Race Fuel Calculator.
pub fn list_combo_fuel_stats(conn: &Connection) -> Result<Vec<ComboFuelStatsSummary>, DbError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            s.track_id,
            MAX(s.track_name) AS track_name,
            s.layout_id,
            MAX(s.track_length_m) AS track_length_m,
            s.car_id,
            MAX(s.car_name) AS car_name,
            COUNT(l.id) AS clean_lap_count,
            AVG(CASE WHEN l.fuel_used_l > 0.05 THEN l.fuel_used_l ELSE NULL END) AS avg_fuel_per_lap_l,
            MAX(CASE WHEN l.fuel_used_l > 0.05 THEN l.fuel_used_l ELSE NULL END) AS max_fuel_per_lap_l,
            AVG(CASE WHEN l.lap_time_sec > 1.0 THEN l.lap_time_sec ELSE NULL END) AS avg_lap_time_sec,
            MIN(CASE WHEN l.lap_time_sec > 1.0 THEN l.lap_time_sec ELSE NULL END) AS best_lap_time_sec
        FROM sessions s
        INNER JOIN laps l ON l.session_id = s.id
        WHERE l.is_valid = 1
          AND l.is_outlap = 0
          AND l.is_inlap = 0
        GROUP BY s.track_id, s.layout_id, s.car_id
        ORDER BY MAX(s.id) DESC
        "#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(ComboFuelStatsSummary {
            track_id: row.get(0)?,
            track_name: row.get(1)?,
            layout_id: row.get(2)?,
            track_length_m: row.get(3)?,
            car_id: row.get(4)?,
            car_name: row.get(5)?,
            clean_lap_count: row.get::<_, i64>(6)?.max(0) as u32,
            avg_fuel_per_lap_l: row.get(7)?,
            max_fuel_per_lap_l: row.get(8)?,
            avg_lap_time_sec: row.get(9)?,
            best_lap_time_sec: row.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_session_by_id(
    conn: &Connection,
    session_id: i64,
) -> Result<Option<SessionSummary>, DbError> {
    match conn.query_row(
        r#"
        SELECT
            s.id, s.sim, s.track_id, s.track_name, s.layout_id, s.track_length_m,
            s.car_id, s.car_name, s.session_type, s.ambient_temp_c, s.track_temp_c,
            s.setup_id, s.started_at, s.ended_at,
            COUNT(l.id) AS lap_count
        FROM sessions s
        LEFT JOIN laps l ON l.session_id = s.id
        WHERE s.id = ?1
        GROUP BY s.id
        "#,
        params![session_id],
        |row| {
            Ok(SessionSummary {
                id: row.get(0)?,
                sim: row.get(1)?,
                track_id: row.get(2)?,
                track_name: row.get(3)?,
                layout_id: row.get(4)?,
                track_length_m: row.get(5)?,
                car_id: row.get(6)?,
                car_name: row.get(7)?,
                session_type: row.get(8)?,
                ambient_temp_c: row.get(9)?,
                track_temp_c: row.get(10)?,
                setup_id: row.get(11)?,
                started_at: row.get(12)?,
                ended_at: row.get(13)?,
                lap_count: row.get(14)?,
            })
        },
    ) {
        Ok(s) => Ok(Some(s)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::Sqlite(e)),
    }
}

pub fn get_lap_by_id(conn: &Connection, lap_id: i64) -> Result<Option<LapSummary>, DbError> {
    match conn.query_row(
        r#"
        SELECT
            l.id, l.session_id, l.lap_number, l.lap_time_sec,
            l.sector_1_sec, l.sector_2_sec, l.sector_3_sec,
            l.is_valid, l.is_outlap, l.is_inlap,
            l.fuel_start_l, l.fuel_used_l,
            l.max_speed_kmh, l.min_speed_kmh, l.avg_speed_kmh,
            COUNT(ls.dist_m) AS sample_count,
            l.created_at
        FROM laps l
        LEFT JOIN lap_samples ls ON ls.lap_id = l.id
        WHERE l.id = ?1
        GROUP BY l.id
        "#,
        params![lap_id],
        |row| {
            Ok(LapSummary {
                id: row.get(0)?,
                session_id: row.get(1)?,
                lap_number: row.get(2)?,
                lap_time_sec: row.get(3)?,
                sector_1_sec: row.get(4)?,
                sector_2_sec: row.get(5)?,
                sector_3_sec: row.get(6)?,
                is_valid: row.get::<_, i64>(7)? != 0,
                is_outlap: row.get::<_, i64>(8)? != 0,
                is_inlap: row.get::<_, i64>(9)? != 0,
                fuel_start_l: row.get(10)?,
                fuel_used_l: row.get(11)?,
                max_speed_kmh: row.get(12)?,
                min_speed_kmh: row.get(13)?,
                avg_speed_kmh: row.get(14)?,
                sample_count: row.get(15)?,
                created_at: row.get(16)?,
            })
        },
    ) {
        Ok(l) => Ok(Some(l)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::Sqlite(e)),
    }
}

pub fn create_setup(conn: &Connection, rec: &NewSetupRecord) -> Result<i64, DbError> {
    conn.execute(
        r#"
        INSERT INTO setups (
            car_id, car_name, track_id, track_name, tag, parent_setup_id, notes, params_json
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
        params![
            rec.car_id,
            rec.car_name,
            rec.track_id,
            rec.track_name,
            rec.tag,
            rec.parent_setup_id,
            rec.notes,
            rec.params_json,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_setup(
    conn: &Connection,
    id: i64,
    tag: &str,
    notes: Option<&str>,
    params_json: &str,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE setups SET tag = ?1, notes = ?2, params_json = ?3 WHERE id = ?4",
        params![tag, notes, params_json, id],
    )?;
    Ok(())
}

pub fn delete_setup(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM setups WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn get_setup_by_id(conn: &Connection, id: i64) -> Result<Option<SetupRecord>, DbError> {
    match conn.query_row(
        r#"
        SELECT id, car_id, car_name, track_id, track_name, tag, parent_setup_id, notes, params_json, created_at
        FROM setups WHERE id = ?1
        "#,
        params![id],
        |row| {
            Ok(SetupRecord {
                id: row.get(0)?,
                car_id: row.get(1)?,
                car_name: row.get(2)?,
                track_id: row.get(3)?,
                track_name: row.get(4)?,
                tag: row.get(5)?,
                parent_setup_id: row.get(6)?,
                notes: row.get(7)?,
                params_json: row.get(8)?,
                created_at: row.get(9)?,
            })
        },
    ) {
        Ok(s) => Ok(Some(s)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::Sqlite(e)),
    }
}

pub fn list_setups(
    conn: &Connection,
    car_id: Option<i32>,
    track_id: Option<i32>,
) -> Result<Vec<SetupRecord>, DbError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT id, car_id, car_name, track_id, track_name, tag, parent_setup_id, notes, params_json, created_at
        FROM setups
        WHERE (?1 IS NULL OR car_id = ?1)
          AND (?2 IS NULL OR track_id = ?2)
        ORDER BY id DESC
        "#,
    )?;
    let rows = stmt.query_map(params![car_id, track_id], |row| {
        Ok(SetupRecord {
            id: row.get(0)?,
            car_id: row.get(1)?,
            car_name: row.get(2)?,
            track_id: row.get(3)?,
            track_name: row.get(4)?,
            tag: row.get(5)?,
            parent_setup_id: row.get(6)?,
            notes: row.get(7)?,
            params_json: row.get(8)?,
            created_at: row.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn next_correlative_tag(source_tag: &str) -> String {
    if let Some(rest) = source_tag.strip_prefix('v') {
        if let Some((num_str, suffix)) = rest.split_once('_') {
            if let Ok(n) = num_str.parse::<u32>() {
                return format!("v{}_{suffix}", n + 1);
            }
        }
    }
    format!("v2_{source_tag}")
}

pub fn clone_setup(
    conn: &Connection,
    source_id: i64,
    custom_tag: Option<&str>,
) -> Result<SetupRecord, DbError> {
    let src = get_setup_by_id(conn, source_id)?
        .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
    let tag = custom_tag
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| next_correlative_tag(&src.tag));

    let new_id = create_setup(
        conn,
        &NewSetupRecord {
            car_id: src.car_id,
            car_name: src.car_name,
            track_id: src.track_id,
            track_name: src.track_name,
            tag,
            parent_setup_id: Some(source_id),
            notes: src.notes,
            params_json: src.params_json,
        },
    )?;

    get_setup_by_id(conn, new_id)?.ok_or(DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
}

pub fn replace_segments_cache(
    conn: &mut Connection,
    lap_id: i64,
    rows: &[NewSegmentCacheRow],
) -> Result<(), DbError> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM segments_cache WHERE lap_id = ?1", params![lap_id])?;
    {
        let mut stmt = tx.prepare_cached(
            r#"
            INSERT INTO segments_cache (
                lap_id, segment_index, start_dist_m, end_dist_m,
                elapsed_time_sec, entry_speed_kmh, min_speed_kmh, exit_speed_kmh,
                brake_start_dist_m, throttle_full_dist_m, coasting_time_sec, avg_tyre_temp_c
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            "#,
        )?;
        for r in rows {
            stmt.execute(params![
                lap_id,
                r.segment_index,
                r.start_dist_m as f64,
                r.end_dist_m as f64,
                r.elapsed_time_sec as f64,
                r.entry_speed_kmh as f64,
                r.min_speed_kmh as f64,
                r.exit_speed_kmh as f64,
                r.brake_start_dist_m.map(|v| v as f64),
                r.throttle_full_dist_m.map(|v| v as f64),
                r.coasting_time_sec as f64,
                r.avg_tyre_temp_c as f64,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn get_segments_cache(conn: &Connection, lap_id: i64) -> Result<Vec<CachedSegmentRow>, DbError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, lap_id, segment_index, start_dist_m, end_dist_m,
            elapsed_time_sec, entry_speed_kmh, min_speed_kmh, exit_speed_kmh,
            brake_start_dist_m, throttle_full_dist_m, coasting_time_sec, avg_tyre_temp_c
        FROM segments_cache
        WHERE lap_id = ?1
        ORDER BY segment_index ASC
        "#,
    )?;
    let rows = stmt.query_map(params![lap_id], |row| {
        Ok(CachedSegmentRow {
            id: row.get(0)?,
            lap_id: row.get(1)?,
            segment_index: row.get(2)?,
            start_dist_m: row.get(3)?,
            end_dist_m: row.get(4)?,
            elapsed_time_sec: row.get(5)?,
            entry_speed_kmh: row.get(6)?,
            min_speed_kmh: row.get(7)?,
            exit_speed_kmh: row.get(8)?,
            brake_start_dist_m: row.get(9)?,
            throttle_full_dist_m: row.get(10)?,
            coasting_time_sec: row.get(11)?,
            avg_tyre_temp_c: row.get(12)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
