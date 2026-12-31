//! Normative SQLite DDL from Section 5.1 of the Technical Specification.

pub const SCHEMA_DDL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA synchronous = NORMAL;

CREATE TABLE IF NOT EXISTS setups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    car_id INTEGER NOT NULL,
    car_name TEXT NOT NULL,
    track_id INTEGER NOT NULL,
    track_name TEXT NOT NULL,
    tag TEXT NOT NULL,
    parent_setup_id INTEGER,
    notes TEXT,
    params_json TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY(parent_setup_id) REFERENCES setups(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sim TEXT NOT NULL DEFAULT 'RaceRoom',
    track_id INTEGER NOT NULL,
    track_name TEXT NOT NULL,
    layout_id INTEGER NOT NULL,
    track_length_m REAL NOT NULL,
    car_id INTEGER NOT NULL,
    car_name TEXT NOT NULL,
    session_type TEXT NOT NULL,
    ambient_temp_c REAL,
    track_temp_c REAL,
    setup_id INTEGER,
    started_at DATETIME NOT NULL,
    ended_at DATETIME,
    notes TEXT,
    FOREIGN KEY(setup_id) REFERENCES setups(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS laps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id INTEGER NOT NULL,
    lap_number INTEGER NOT NULL,
    lap_time_sec REAL NOT NULL,
    sector_1_sec REAL,
    sector_2_sec REAL,
    sector_3_sec REAL,
    is_valid INTEGER NOT NULL DEFAULT 1,
    is_outlap INTEGER NOT NULL DEFAULT 0,
    is_inlap INTEGER NOT NULL DEFAULT 0,
    fuel_start_l REAL,
    fuel_used_l REAL,
    max_speed_kmh REAL,
    min_speed_kmh REAL,
    avg_speed_kmh REAL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS lap_samples (
    lap_id INTEGER NOT NULL,
    dist_m REAL NOT NULL,
    time_from_lap_start_sec REAL NOT NULL,
    speed_kmh REAL NOT NULL,
    throttle_pct REAL NOT NULL,
    brake_pct REAL NOT NULL,
    clutch_pct REAL NOT NULL,
    steer_norm REAL NOT NULL,
    gear INTEGER NOT NULL,
    rpm REAL NOT NULL,
    g_lat REAL NOT NULL,
    g_lon REAL NOT NULL,
    tyre_temp_fl_c REAL NOT NULL,
    tyre_temp_fr_c REAL NOT NULL,
    tyre_temp_rl_c REAL NOT NULL,
    tyre_temp_rr_c REAL NOT NULL,
    tyre_wear_fl_pct REAL NOT NULL,
    tyre_wear_fr_pct REAL NOT NULL,
    tyre_wear_rl_pct REAL NOT NULL,
    tyre_wear_rr_pct REAL NOT NULL,
    brake_temp_fl_c REAL NOT NULL,
    brake_temp_fr_c REAL NOT NULL,
    brake_temp_rl_c REAL NOT NULL,
    brake_temp_rr_c REAL NOT NULL,
    PRIMARY KEY(lap_id, dist_m),
    FOREIGN KEY(lap_id) REFERENCES laps(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS segments_cache (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    lap_id INTEGER NOT NULL,
    segment_index INTEGER NOT NULL,
    start_dist_m REAL NOT NULL,
    end_dist_m REAL NOT NULL,
    elapsed_time_sec REAL NOT NULL,
    entry_speed_kmh REAL NOT NULL,
    min_speed_kmh REAL NOT NULL,
    exit_speed_kmh REAL NOT NULL,
    brake_start_dist_m REAL,
    throttle_full_dist_m REAL,
    coasting_time_sec REAL NOT NULL,
    avg_tyre_temp_c REAL NOT NULL,
    FOREIGN KEY(lap_id) REFERENCES laps(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_sessions_car_track ON sessions(car_id, track_id);
CREATE INDEX IF NOT EXISTS idx_laps_session_valid ON laps(session_id, is_valid);
CREATE INDEX IF NOT EXISTS idx_samples_lookup ON lap_samples(lap_id, dist_m);
CREATE INDEX IF NOT EXISTS idx_segments_lap ON segments_cache(lap_id, segment_index);
"#;
