//! In-memory 5-meter spatial reference lap delta engine (Section 6.3 Widget 3).
//!
//! Runs strictly in RAM on the Hot Path (zero SQLite queries during live driving).
//! Supports three reference targets: Session Best, Historical Best (loaded once from
//! SQLite outside the Hot Path), and an imported JSON lap file.

use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use super::normalizer::{NormalizedLapSample, SAMPLE_STEP_METERS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeltaReferenceMode {
    #[default]
    SessionBest,
    HistoricalBest,
    LoadedFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceLapCurve {
    pub label: String,
    pub lap_time_sec: f32,
    pub track_length_m: f32,
    pub step_m: f32,
    pub times_sec: Vec<f32>,
}

impl ReferenceLapCurve {
    /// Builds a uniform spatial curve from 5m-normalized samples.
    pub fn from_normalized_samples(
        label: String,
        lap_time_sec: f32,
        track_length_m: f32,
        samples: &[NormalizedLapSample],
    ) -> Option<Self> {
        if samples.len() < 2
            || !lap_time_sec.is_finite()
            || lap_time_sec <= 0.0
            || !track_length_m.is_finite()
            || track_length_m <= 0.0
        {
            return None;
        }

        let times_sec: Vec<f32> = samples
            .iter()
            .map(|s| s.time_from_lap_start_sec)
            .collect();
        if !times_sec.iter().all(|t| t.is_finite()) {
            return None;
        }

        let step_m = if samples.len() >= 2 {
            let inferred = samples[1].dist_m - samples[0].dist_m;
            if inferred.is_finite() && inferred > 0.1 {
                inferred
            } else {
                SAMPLE_STEP_METERS
            }
        } else {
            SAMPLE_STEP_METERS
        };

        Some(Self {
            label,
            lap_time_sec,
            track_length_m,
            step_m,
            times_sec,
        })
    }

    /// Validates a curve loaded from an external JSON file.
    pub fn validate(&self) -> Result<(), String> {
        if self.times_sec.len() < 2 {
            return Err("Reference lap curve requires at least 2 samples".to_string());
        }
        if !self.step_m.is_finite() || self.step_m <= 0.0 {
            return Err("Reference lap step_m must be finite and > 0".to_string());
        }
        if !self.track_length_m.is_finite() || self.track_length_m <= 0.0 {
            return Err("Reference lap track_length_m must be finite and > 0".to_string());
        }
        if !self.lap_time_sec.is_finite() || self.lap_time_sec <= 0.0 {
            return Err("Reference lap lap_time_sec must be finite and > 0".to_string());
        }
        if !self.times_sec.iter().all(|t| t.is_finite()) {
            return Err("Reference lap times_sec contains non-finite values".to_string());
        }
        Ok(())
    }

    /// Computes `current_lap_time_sec - reference_time_at(dist_m)`.
    ///
    /// Negative values mean faster than reference (green), positive mean slower (red).
    /// Returns `None` during the first 5 m right after start/finish to avoid crossing noise.
    pub fn evaluate_delta(&self, dist_m: f32, current_lap_time_sec: f32) -> Option<f32> {
        if self.times_sec.len() < 2
            || !self.step_m.is_finite()
            || self.step_m <= 0.0
            || !dist_m.is_finite()
            || !current_lap_time_sec.is_finite()
            || dist_m < 5.0
            || current_lap_time_sec <= 0.0
        {
            return None;
        }

        let max_idx = self.times_sec.len() - 1;
        let scaled = (dist_m / self.step_m).clamp(0.0, max_idx as f32);
        let idx = (scaled.floor() as usize).min(max_idx);
        let next_idx = (idx + 1).min(max_idx);
        let alpha = (scaled - idx as f32).clamp(0.0, 1.0);

        let ref_t = self.times_sec[idx] + (self.times_sec[next_idx] - self.times_sec[idx]) * alpha;
        let delta = current_lap_time_sec - ref_t;
        delta.is_finite().then_some(delta)
    }
}

#[derive(Debug, Default)]
struct DeltaReferenceState {
    mode: DeltaReferenceMode,
    session_best: Option<ReferenceLapCurve>,
    historical_best: Option<ReferenceLapCurve>,
    loaded_file: Option<ReferenceLapCurve>,
}

/// Thread-safe RAM store shared between the 60 Hz collector and Tauri UI commands.
#[derive(Clone, Default)]
pub struct DeltaReferenceStore {
    inner: Arc<RwLock<DeltaReferenceState>>,
}

impl DeltaReferenceStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> DeltaReferenceMode {
        self.inner.read().map(|s| s.mode).unwrap_or_default()
    }

    pub fn set_mode(&self, mode: DeltaReferenceMode) {
        if let Ok(mut s) = self.inner.write() {
            s.mode = mode;
        }
    }

    pub fn clear_session_best(&self) {
        if let Ok(mut s) = self.inner.write() {
            s.session_best = None;
        }
    }

    /// Updates `session_best` if the completed lap is clean (valid, not outlap, not inlap)
    /// and strictly faster than the current session reference.
    pub fn maybe_update_session_best(
        &self,
        is_valid: bool,
        is_outlap: bool,
        is_inlap: bool,
        curve: ReferenceLapCurve,
    ) -> bool {
        if !is_valid || is_outlap || is_inlap || curve.validate().is_err() {
            return false;
        }
        if let Ok(mut s) = self.inner.write() {
            let should_replace = match s.session_best.as_ref() {
                Some(existing) => curve.lap_time_sec < existing.lap_time_sec,
                None => true,
            };
            if should_replace {
                s.session_best = Some(curve);
                return true;
            }
        }
        false
    }

    pub fn set_historical_best(&self, curve: Option<ReferenceLapCurve>) {
        if let Ok(mut s) = self.inner.write() {
            s.historical_best = curve;
        }
    }

    pub fn set_loaded_file(&self, curve: Option<ReferenceLapCurve>) {
        if let Ok(mut s) = self.inner.write() {
            s.loaded_file = curve;
        }
    }

    /// Returns the currently selected reference curve (if loaded) for exporting.
    pub fn active_curve(&self) -> Option<ReferenceLapCurve> {
        let s = self.inner.read().ok()?;
        match s.mode {
            DeltaReferenceMode::SessionBest => s.session_best.clone(),
            DeltaReferenceMode::HistoricalBest => s.historical_best.clone(),
            DeltaReferenceMode::LoadedFile => s.loaded_file.clone(),
        }
    }

    pub fn active_label(&self) -> (DeltaReferenceMode, Option<String>) {
        let Ok(s) = self.inner.read() else {
            return (DeltaReferenceMode::SessionBest, None);
        };
        let label = match s.mode {
            DeltaReferenceMode::SessionBest => s.session_best.as_ref().map(|c| c.label.clone()),
            DeltaReferenceMode::HistoricalBest => {
                s.historical_best.as_ref().map(|c| c.label.clone())
            }
            DeltaReferenceMode::LoadedFile => s.loaded_file.as_ref().map(|c| c.label.clone()),
        };
        (s.mode, label)
    }

    /// Evaluates live delta in O(1) strictly from RAM.
    pub fn evaluate_live(
        &self,
        dist_m: f32,
        current_lap_time_sec: f32,
        fallback_sim_delta: Option<f32>,
    ) -> (Option<f32>, DeltaReferenceMode, Option<String>) {
        let Ok(s) = self.inner.read() else {
            return (fallback_sim_delta, DeltaReferenceMode::SessionBest, None);
        };

        let active = match s.mode {
            DeltaReferenceMode::SessionBest => s.session_best.as_ref(),
            DeltaReferenceMode::HistoricalBest => s.historical_best.as_ref(),
            DeltaReferenceMode::LoadedFile => s.loaded_file.as_ref(),
        };

        match active {
            Some(curve) => (
                curve.evaluate_delta(dist_m, current_lap_time_sec),
                s.mode,
                Some(curve.label.clone()),
            ),
            None => {
                let delta = if s.mode == DeltaReferenceMode::SessionBest {
                    fallback_sim_delta
                } else {
                    None
                };
                (delta, s.mode, None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_curve(label: &str, total_sec: f32) -> ReferenceLapCurve {
        ReferenceLapCurve {
            label: label.to_string(),
            lap_time_sec: total_sec,
            track_length_m: 20.0,
            step_m: 5.0,
            times_sec: vec![0.0, 2.0, 4.0, 6.0, 8.0],
        }
    }

    #[test]
    fn evaluates_delta_with_linear_interpolation() {
        let curve = make_curve("Ref", 8.0);
        // Suppressed inside first 5 m
        assert_eq!(curve.evaluate_delta(3.0, 1.0), None);
        // At 7.5 m, ref time = 3.0 s; current 2.75 s => -0.25 s (faster)
        let d_fast = curve.evaluate_delta(7.5, 2.75).unwrap();
        assert!((d_fast - (-0.25)).abs() < 1e-4);
        // At 12.5 m, ref time = 5.0 s; current 5.40 s => +0.40 s (slower)
        let d_slow = curve.evaluate_delta(12.5, 5.40).unwrap();
        assert!((d_slow - 0.40).abs() < 1e-4);
    }

    #[test]
    fn store_updates_session_best_only_for_faster_clean_laps() {
        let store = DeltaReferenceStore::new();
        assert!(store.maybe_update_session_best(true, false, false, make_curve("Lap 1", 92.5)));
        assert!(!store.maybe_update_session_best(true, false, false, make_curve("Lap 2", 93.1)));
        assert!(!store.maybe_update_session_best(false, false, false, make_curve("Cut", 88.0)));
        assert!(!store.maybe_update_session_best(true, true, false, make_curve("Outlap", 85.0)));
        assert!(!store.maybe_update_session_best(true, false, true, make_curve("Inlap", 84.0)));
        assert!(store.maybe_update_session_best(true, false, false, make_curve("Lap 3", 91.2)));

        let (mode, label) = store.active_label();
        assert_eq!(mode, DeltaReferenceMode::SessionBest);
        assert_eq!(label.as_deref(), Some("Lap 3"));
    }
}
