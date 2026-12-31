//! Asynchronous Cold-Path batch writer thread decoupled from the 60 Hz Hot Path
//! (Section 2.4). Performs 5-meter interpolation and single-transaction SQLite inserts.

use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};

use crate::core::exporter::segmentation::compute_lap_segments;
use crate::core::telemetry::normalizer::{
    interpolate_lap_samples_with_step, NormalizedLapSample, RawLapSample, SAMPLE_STEP_METERS,
};

use super::connection::{open_database, DbError};
use super::repository::{
    create_session, end_session, get_combo_fuel_pace_seed, get_lap_samples,
    insert_lap_with_samples, replace_segments_cache, ComboFuelPaceSeed, NewLapRecord,
    NewSegmentCacheRow, NewSessionRecord,
};

#[derive(Debug, Clone)]
pub struct CompletedLapPayload {
    pub session_id: i64,
    pub track_length_m: f32,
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
    pub cover_full_track: bool,
    pub raw_samples: Vec<RawLapSample>,
}

#[derive(Debug, Clone, Default)]
pub struct ComboHistoricalSeed {
    pub historical_seed_samples: Option<Vec<NormalizedLapSample>>,
    pub fuel_pace_seed: ComboFuelPaceSeed,
}

pub struct StartSessionOutcome {
    pub session_id: i64,
    pub historical_seed_samples: Option<Vec<NormalizedLapSample>>,
    pub fuel_pace_seed: ComboFuelPaceSeed,
}

pub enum PersistenceCommand {
    LoadComboSeed {
        track_id: i32,
        layout_id: i32,
        car_id: i32,
        reply: mpsc::SyncSender<Result<ComboHistoricalSeed, String>>,
    },
    StartSession {
        record: NewSessionRecord,
        reply: mpsc::SyncSender<Result<StartSessionOutcome, String>>,
    },
    PersistLap(CompletedLapPayload),
    EndSession {
        session_id: i64,
        ended_at: String,
    },
    FlushBarrier(mpsc::SyncSender<()>),
    Shutdown,
}

#[derive(Clone)]
pub struct BatchWriterHandle {
    tx: mpsc::Sender<PersistenceCommand>,
    persisted_laps: Arc<AtomicU64>,
    last_session_id: Arc<AtomicI64>,
}

impl BatchWriterHandle {
    pub fn load_combo_seed_sync(
        &self,
        track_id: i32,
        layout_id: i32,
        car_id: i32,
    ) -> Result<ComboHistoricalSeed, String> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(PersistenceCommand::LoadComboSeed {
                track_id,
                layout_id,
                car_id,
                reply: reply_tx,
            })
            .map_err(|e| format!("BatchWriter channel closed: {e}"))?;
        reply_rx
            .recv()
            .map_err(|e| format!("BatchWriter reply failed: {e}"))?
    }

    pub fn start_session_sync(&self, record: NewSessionRecord) -> Result<i64, String> {
        self.start_session_with_seed_sync(record)
            .map(|out| out.session_id)
    }

    pub fn start_session_with_seed_sync(
        &self,
        record: NewSessionRecord,
    ) -> Result<StartSessionOutcome, String> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(PersistenceCommand::StartSession {
                record,
                reply: reply_tx,
            })
            .map_err(|e| format!("BatchWriter channel closed: {e}"))?;
        let outcome = reply_rx
            .recv()
            .map_err(|e| format!("BatchWriter reply failed: {e}"))??;
        self.last_session_id
            .store(outcome.session_id, Ordering::Relaxed);
        Ok(outcome)
    }

    pub fn persist_lap(&self, payload: CompletedLapPayload) -> Result<(), String> {
        self.tx
            .send(PersistenceCommand::PersistLap(payload))
            .map_err(|e| format!("BatchWriter channel closed: {e}"))
    }

    pub fn end_session(&self, session_id: i64, ended_at: String) -> Result<(), String> {
        self.tx
            .send(PersistenceCommand::EndSession {
                session_id,
                ended_at,
            })
            .map_err(|e| format!("BatchWriter channel closed: {e}"))
    }

    /// Blocks until all previously enqueued commands have committed to SQLite.
    pub fn flush_sync(&self) -> Result<(), String> {
        let (done_tx, done_rx) = mpsc::sync_channel(1);
        self.tx
            .send(PersistenceCommand::FlushBarrier(done_tx))
            .map_err(|e| format!("BatchWriter channel closed: {e}"))?;
        done_rx
            .recv()
            .map_err(|e| format!("BatchWriter flush failed: {e}"))
    }

    pub fn persisted_laps_count(&self) -> u64 {
        self.persisted_laps.load(Ordering::Relaxed)
    }

    pub fn last_session_id(&self) -> Option<i64> {
        let id = self.last_session_id.load(Ordering::Relaxed);
        if id > 0 { Some(id) } else { None }
    }
}

pub struct BatchWriter {
    handle: BatchWriterHandle,
    worker: Option<JoinHandle<()>>,
}

impl BatchWriter {
    pub fn spawn(db_path: PathBuf) -> Result<Self, DbError> {
        // Initialize schema & WAL eagerly so readers can open concurrently immediately.
        let _init_conn = open_database(&db_path)?;
        drop(_init_conn);

        let (tx, rx) = mpsc::channel::<PersistenceCommand>();
        let persisted_laps = Arc::new(AtomicU64::new(0));
        let last_session_id = Arc::new(AtomicI64::new(0));
        let persisted_clone = Arc::clone(&persisted_laps);

        let worker = thread::Builder::new()
            .name("r3e-db-batch-writer".to_string())
            .spawn(move || {
                let mut conn = match open_database(&db_path) {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("[BatchWriter] Failed to open SQLite DB: {err}");
                        return;
                    }
                };

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        PersistenceCommand::LoadComboSeed {
                            track_id,
                            layout_id,
                            car_id,
                            reply,
                        } => {
                            let seed = load_combo_historical_seed(&conn, track_id, layout_id, car_id);
                            let _ = reply.send(Ok(seed));
                        }
                        PersistenceCommand::StartSession { record, reply } => {
                            let res = create_session(&conn, &record)
                                .map(|session_id| {
                                    // Seed braking zones & fuel/pace averages once on session start (Cold Path).
                                    let seed = load_combo_historical_seed(
                                        &conn,
                                        record.track_id,
                                        record.layout_id,
                                        record.car_id,
                                    );
                                    StartSessionOutcome {
                                        session_id,
                                        historical_seed_samples: seed.historical_seed_samples,
                                        fuel_pace_seed: seed.fuel_pace_seed,
                                    }
                                })
                                .map_err(|e| e.to_string());
                            let _ = reply.send(res);
                        }
                        PersistenceCommand::PersistLap(payload) => {
                            let normalized = interpolate_lap_samples_with_step(
                                &payload.raw_samples,
                                payload.track_length_m,
                                SAMPLE_STEP_METERS,
                                payload.cover_full_track,
                            );

                            let record = NewLapRecord {
                                session_id: payload.session_id,
                                lap_number: payload.lap_number,
                                lap_time_sec: payload.lap_time_sec,
                                sector_1_sec: payload.sector_1_sec,
                                sector_2_sec: payload.sector_2_sec,
                                sector_3_sec: payload.sector_3_sec,
                                is_valid: payload.is_valid,
                                is_outlap: payload.is_outlap,
                                is_inlap: payload.is_inlap,
                                fuel_start_l: payload.fuel_start_l,
                                fuel_used_l: payload.fuel_used_l,
                                max_speed_kmh: payload.max_speed_kmh,
                                min_speed_kmh: payload.min_speed_kmh,
                                avg_speed_kmh: payload.avg_speed_kmh,
                            };

                            match insert_lap_with_samples(&mut conn, &record, &normalized) {
                                Ok(lap_id) => {
                                    if payload.cover_full_track && !normalized.is_empty() {
                                        let segs = compute_lap_segments(
                                            &normalized,
                                            payload.track_length_m,
                                        );
                                        let cache_rows: Vec<NewSegmentCacheRow> = segs
                                            .into_iter()
                                            .map(|s| NewSegmentCacheRow {
                                                segment_index: s.segment_index,
                                                start_dist_m: s.start_dist_m,
                                                end_dist_m: s.end_dist_m,
                                                elapsed_time_sec: s.elapsed_time_sec,
                                                entry_speed_kmh: s.entry_speed_kmh,
                                                min_speed_kmh: s.min_speed_kmh,
                                                exit_speed_kmh: s.exit_speed_kmh,
                                                brake_start_dist_m: s.brake_start_dist_m,
                                                throttle_full_dist_m: s.throttle_full_dist_m,
                                                coasting_time_sec: s.coasting_time_sec,
                                                avg_tyre_temp_c: s.avg_tyre_temp_c,
                                            })
                                            .collect();
                                        if let Err(err) =
                                            replace_segments_cache(&mut conn, lap_id, &cache_rows)
                                        {
                                            eprintln!(
                                                "[BatchWriter] Failed to cache segments for lap {lap_id}: {err}"
                                            );
                                        }
                                    }
                                    persisted_clone.fetch_add(1, Ordering::Relaxed);
                                }
                                Err(err) => {
                                    eprintln!("[BatchWriter] Failed to persist lap: {err}");
                                }
                            }
                        }
                        PersistenceCommand::EndSession {
                            session_id,
                            ended_at,
                        } => {
                            if let Err(err) = end_session(&conn, session_id, &ended_at) {
                                eprintln!("[BatchWriter] Failed to end session {session_id}: {err}");
                            }
                        }
                        PersistenceCommand::FlushBarrier(done) => {
                            let _ = done.send(());
                        }
                        PersistenceCommand::Shutdown => {
                            break;
                        }
                    }
                }
            })?;

        Ok(Self {
            handle: BatchWriterHandle {
                tx,
                persisted_laps,
                last_session_id,
            },
            worker: Some(worker),
        })
    }

    pub fn handle(&self) -> BatchWriterHandle {
        self.handle.clone()
    }

    pub fn shutdown(&mut self) {
        let _ = self.handle.tx.send(PersistenceCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for BatchWriter {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn load_combo_historical_seed(
    conn: &rusqlite::Connection,
    track_id: i32,
    layout_id: i32,
    car_id: i32,
) -> ComboHistoricalSeed {
    let seed_lap_id: Option<i64> = conn
        .query_row(
            r#"
            SELECT l.id
            FROM laps l
            INNER JOIN sessions s ON s.id = l.session_id
            WHERE s.track_id = ?1
              AND s.layout_id = ?2
              AND s.car_id = ?3
              AND l.is_valid = 1
              AND l.is_outlap = 0
              AND l.is_inlap = 0
            ORDER BY l.lap_time_sec ASC
            LIMIT 1
            "#,
            rusqlite::params![track_id, layout_id, car_id],
            |r| r.get(0),
        )
        .ok();
    let historical_seed_samples = seed_lap_id
        .and_then(|lid| get_lap_samples(conn, lid).ok())
        .filter(|v| v.len() >= 12);
    let fuel_pace_seed = get_combo_fuel_pace_seed(conn, track_id, layout_id, car_id)
        .unwrap_or_default();
    ComboHistoricalSeed {
        historical_seed_samples,
        fuel_pace_seed,
    }
}
