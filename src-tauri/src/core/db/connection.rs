//! SQLite connection setup enforcing WAL mode, foreign keys, and schema initialization.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use thiserror::Error;

use super::schema::SCHEMA_DDL;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Failed to create database directory: {0}")]
    Io(#[from] std::io::Error),
}

/// Returns the default standalone database path `%APPDATA%/R3ETelemetry/telemetry.db`.
pub fn default_db_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("R3ETelemetry").join("telemetry.db")
}

/// Opens a SQLite database at `path`, enables WAL & foreign keys, and applies the DDL.
pub fn open_database(path: impl AsRef<Path>) -> Result<Connection, DbError> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA busy_timeout = 5000;")?;
    conn.execute_batch(SCHEMA_DDL)?;
    Ok(conn)
}

/// Queries the active journal mode (returns `"wal"` for file-backed DBs).
pub fn query_journal_mode(conn: &Connection) -> Result<String, DbError> {
    let mode: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
    Ok(mode.to_lowercase())
}

/// Queries whether SQLite foreign key enforcement is enabled.
pub fn query_foreign_keys(conn: &Connection) -> Result<bool, DbError> {
    let enabled: i64 = conn.query_row("PRAGMA foreign_keys;", [], |r| r.get(0))?;
    Ok(enabled == 1)
}
