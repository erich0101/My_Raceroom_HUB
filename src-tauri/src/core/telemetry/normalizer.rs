//! Spatial linear interpolator normalizing 60 Hz raw lap samples onto a fixed 5-meter grid
//! (Sections 5.1, 5.2, and 11.1).

use serde::{Deserialize, Serialize};

use super::validator::ValidatedFrame;

/// Normative spatial resolution between consecutive `lap_samples` rows.
pub const SAMPLE_STEP_METERS: f32 = 5.0;

/// Raw time-based sample captured on the 60 Hz Hot Path.
#[derive(Debug, Clone, Copy)]
pub struct RawLapSample {
    pub dist_m: f32,
    pub time_from_lap_start_sec: f32,
    pub speed_kmh: f32,
    pub throttle_pct: f32,
    pub brake_pct: f32,
    pub clutch_pct: f32,
    pub steer_norm: f32,
    pub gear: i32,
    pub rpm: f32,
    pub g_lat: f32,
    pub g_lon: f32,
    pub tyre_temp_c: [f32; 4],
    pub tyre_wear_pct: [f32; 4],
    pub brake_temp_c: [f32; 4],
}

impl RawLapSample {
    pub fn from_frame(frame: &ValidatedFrame) -> Self {
        Self {
            dist_m: frame.lap_distance_m,
            time_from_lap_start_sec: frame.lap_time_current_sec,
            speed_kmh: frame.speed_kmh,
            throttle_pct: frame.throttle_pct,
            brake_pct: frame.brake_pct,
            clutch_pct: frame.clutch_pct,
            steer_norm: frame.steer_norm,
            gear: frame.gear,
            rpm: frame.rpm,
            g_lat: frame.g_lat,
            g_lon: frame.g_lon,
            tyre_temp_c: frame.tyre_temp_avg_c,
            tyre_wear_pct: frame.tyre_wear_pct,
            brake_temp_c: frame.brake_temp_c,
        }
    }
}

/// Normalized sample matching the `lap_samples` SQLite table schema (Section 5.1).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedLapSample {
    pub dist_m: f32,
    pub time_from_lap_start_sec: f32,
    pub speed_kmh: f32,
    pub throttle_pct: f32,
    pub brake_pct: f32,
    pub clutch_pct: f32,
    pub steer_norm: f32,
    pub gear: i32,
    pub rpm: f32,
    pub g_lat: f32,
    pub g_lon: f32,
    pub tyre_temp_fl_c: f32,
    pub tyre_temp_fr_c: f32,
    pub tyre_temp_rl_c: f32,
    pub tyre_temp_rr_c: f32,
    pub tyre_wear_fl_pct: f32,
    pub tyre_wear_fr_pct: f32,
    pub tyre_wear_rl_pct: f32,
    pub tyre_wear_rr_pct: f32,
    pub brake_temp_fl_c: f32,
    pub brake_temp_fr_c: f32,
    pub brake_temp_rl_c: f32,
    pub brake_temp_rr_c: f32,
}

impl NormalizedLapSample {
    pub fn all_floats_finite(&self) -> bool {
        [
            self.dist_m,
            self.time_from_lap_start_sec,
            self.speed_kmh,
            self.throttle_pct,
            self.brake_pct,
            self.clutch_pct,
            self.steer_norm,
            self.rpm,
            self.g_lat,
            self.g_lon,
            self.tyre_temp_fl_c,
            self.tyre_temp_fr_c,
            self.tyre_temp_rl_c,
            self.tyre_temp_rr_c,
            self.tyre_wear_fl_pct,
            self.tyre_wear_fr_pct,
            self.tyre_wear_rl_pct,
            self.tyre_wear_rr_pct,
            self.brake_temp_fl_c,
            self.brake_temp_fr_c,
            self.brake_temp_rl_c,
            self.brake_temp_rr_c,
        ]
        .into_iter()
        .all(f32::is_finite)
    }
}

#[inline]
fn lerp(a: f32, b: f32, alpha: f32) -> f32 {
    a + (b - a) * alpha
}

fn interpolate_pair(a: &RawLapSample, b: &RawLapSample, target_dist_m: f32) -> NormalizedLapSample {
    let span = b.dist_m - a.dist_m;
    let alpha = if span > 1e-6 {
        ((target_dist_m - a.dist_m) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };

    NormalizedLapSample {
        dist_m: target_dist_m,
        time_from_lap_start_sec: lerp(a.time_from_lap_start_sec, b.time_from_lap_start_sec, alpha),
        speed_kmh: lerp(a.speed_kmh, b.speed_kmh, alpha),
        throttle_pct: lerp(a.throttle_pct, b.throttle_pct, alpha),
        brake_pct: lerp(a.brake_pct, b.brake_pct, alpha),
        clutch_pct: lerp(a.clutch_pct, b.clutch_pct, alpha),
        steer_norm: lerp(a.steer_norm, b.steer_norm, alpha),
        gear: if alpha < 0.5 { a.gear } else { b.gear },
        rpm: lerp(a.rpm, b.rpm, alpha),
        g_lat: lerp(a.g_lat, b.g_lat, alpha),
        g_lon: lerp(a.g_lon, b.g_lon, alpha),
        tyre_temp_fl_c: lerp(a.tyre_temp_c[0], b.tyre_temp_c[0], alpha),
        tyre_temp_fr_c: lerp(a.tyre_temp_c[1], b.tyre_temp_c[1], alpha),
        tyre_temp_rl_c: lerp(a.tyre_temp_c[2], b.tyre_temp_c[2], alpha),
        tyre_temp_rr_c: lerp(a.tyre_temp_c[3], b.tyre_temp_c[3], alpha),
        tyre_wear_fl_pct: lerp(a.tyre_wear_pct[0], b.tyre_wear_pct[0], alpha),
        tyre_wear_fr_pct: lerp(a.tyre_wear_pct[1], b.tyre_wear_pct[1], alpha),
        tyre_wear_rl_pct: lerp(a.tyre_wear_pct[2], b.tyre_wear_pct[2], alpha),
        tyre_wear_rr_pct: lerp(a.tyre_wear_pct[3], b.tyre_wear_pct[3], alpha),
        brake_temp_fl_c: lerp(a.brake_temp_c[0], b.brake_temp_c[0], alpha),
        brake_temp_fr_c: lerp(a.brake_temp_c[1], b.brake_temp_c[1], alpha),
        brake_temp_rl_c: lerp(a.brake_temp_c[2], b.brake_temp_c[2], alpha),
        brake_temp_rr_c: lerp(a.brake_temp_c[3], b.brake_temp_c[3], alpha),
    }
}

/// Interpolates raw time-series samples onto a uniform 5-meter grid `[0.0, max_covered]`.
///
/// For completed laps, `max_covered` equals `track_length_m` (producing
/// `floor(track_length_m / 5.0) + 1` rows). For aborted partial laps (e.g., simulator crash),
/// pass `cover_full_track = false` to stop at the farthest recorded sample without extrapolating.
pub fn interpolate_lap_samples_with_step(
    raw_frames: &[RawLapSample],
    track_length_m: f32,
    step_m: f32,
    cover_full_track: bool,
) -> Vec<NormalizedLapSample> {
    if raw_frames.is_empty() || !track_length_m.is_finite() || track_length_m <= 0.0 || step_m <= 0.0
    {
        return Vec::new();
    }

    // Build monotonically non-decreasing sequence by distance, discarding invalid floats
    // and micro-jitter backwards (< 0.05m when stationary).
    let mut mono: Vec<RawLapSample> = Vec::with_capacity(raw_frames.len());
    for s in raw_frames {
        if !s.dist_m.is_finite() || !s.time_from_lap_start_sec.is_finite() {
            continue;
        }
        if let Some(last) = mono.last_mut() {
            if s.dist_m < last.dist_m {
                continue;
            }
            if (s.dist_m - last.dist_m).abs() < 1e-4 {
                *last = *s;
                continue;
            }
        }
        mono.push(*s);
    }

    if mono.is_empty() {
        return Vec::new();
    }

    let max_dist = if cover_full_track {
        track_length_m
    } else {
        mono.last().unwrap().dist_m.clamp(0.0, track_length_m)
    };
    let num_steps = (max_dist / step_m).floor() as usize;

    let mut out = Vec::with_capacity(num_steps + 1);
    let mut idx = 0usize;
    let last_idx = mono.len() - 1;

    for k in 0..=num_steps {
        let target_dist = (k as f32) * step_m;

        while idx + 1 <= last_idx && mono[idx + 1].dist_m < target_dist {
            idx += 1;
        }

        let sample = if target_dist <= mono[0].dist_m {
            interpolate_pair(&mono[0], &mono[0], target_dist)
        } else if idx >= last_idx {
            interpolate_pair(&mono[last_idx], &mono[last_idx], target_dist)
        } else {
            interpolate_pair(&mono[idx], &mono[idx + 1], target_dist)
        };

        if sample.all_floats_finite() {
            out.push(sample);
        }
    }

    out
}

/// Interpolates raw samples onto the normative 5.0-meter full-lap grid.
pub fn interpolate_lap_samples(
    raw_frames: &[RawLapSample],
    track_length_m: f32,
) -> Vec<NormalizedLapSample> {
    interpolate_lap_samples_with_step(raw_frames, track_length_m, SAMPLE_STEP_METERS, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_at(dist_m: f32, speed_kmh: f32, throttle_pct: f32, gear: i32, time_s: f32) -> RawLapSample {
        RawLapSample {
            dist_m,
            time_from_lap_start_sec: time_s,
            speed_kmh,
            throttle_pct,
            brake_pct: 100.0 - throttle_pct,
            clutch_pct: 0.0,
            steer_norm: 0.1,
            gear,
            rpm: 5000.0 + dist_m,
            g_lat: 0.25,
            g_lon: -0.1,
            tyre_temp_c: [85.0, 86.0, 80.0, 81.0],
            tyre_wear_pct: [98.0, 98.5, 99.0, 99.2],
            brake_temp_c: [400.0, 410.0, 350.0, 355.0],
        }
    }

    #[test]
    fn generates_exact_5m_grid_for_nurburgring_sprint() {
        let track_len = 3629.0;
        let raw: Vec<RawLapSample> = (0..=3629)
            .step_by(3)
            .map(|d| raw_at(d as f32, 100.0 + d as f32 * 0.02, 100.0, 4, d as f32 / 50.0))
            .collect();

        let normalized = interpolate_lap_samples(&raw, track_len);
        assert_eq!(normalized.len(), 726); // 0, 5, ..., 3625
        assert!((normalized.first().unwrap().dist_m - 0.0).abs() < 1e-6);
        assert!((normalized.last().unwrap().dist_m - 3625.0).abs() < 1e-6);

        for (i, s) in normalized.iter().enumerate() {
            assert!((s.dist_m - (i as f32 * 5.0)).abs() < 1e-4);
            assert!(s.all_floats_finite());
        }
    }

    #[test]
    fn linear_interpolation_matches_analytical_function() {
        let raw = vec![
            raw_at(0.0, 100.0, 0.0, 2, 0.0),
            raw_at(10.0, 200.0, 100.0, 4, 0.5),
            raw_at(20.0, 150.0, 50.0, 3, 1.0),
        ];

        let out = interpolate_lap_samples(&raw, 20.0);
        assert_eq!(out.len(), 5); // 0, 5, 10, 15, 20

        // At 5.0 m (midpoint between 0 and 10)
        assert!((out[1].speed_kmh - 150.0).abs() < 1e-4);
        assert!((out[1].throttle_pct - 50.0).abs() < 1e-4);
        assert!((out[1].time_from_lap_start_sec - 0.25).abs() < 1e-4);

        // At 15.0 m (midpoint between 10 and 20)
        assert!((out[3].speed_kmh - 175.0).abs() < 1e-4);
        assert!((out[3].throttle_pct - 75.0).abs() < 1e-4);
        assert!((out[3].time_from_lap_start_sec - 0.75).abs() < 1e-4);
    }

    #[test]
    fn gear_uses_nearest_neighbor_without_intermediate_values() {
        let raw = vec![
            raw_at(0.0, 220.0, 0.0, 5, 0.0),
            raw_at(10.0, 90.0, 0.0, 2, 0.3),
        ];

        let out = interpolate_lap_samples(&raw, 10.0);
        for s in out {
            assert!(
                s.gear == 5 || s.gear == 2,
                "Expected discrete gear 5 or 2, got {}",
                s.gear
            );
        }
    }

    #[test]
    fn handles_jitter_and_partial_aborted_laps() {
        let raw = vec![
            raw_at(0.0, 100.0, 100.0, 2, 0.0),
            raw_at(8.0, 120.0, 100.0, 2, 0.2),
            raw_at(7.5, 118.0, 90.0, 2, 0.21), // micro-jitter backwards -> ignored
            raw_at(16.0, 140.0, 100.0, 3, 0.4),
        ];

        let out = interpolate_lap_samples_with_step(&raw, 3629.0, 5.0, false);
        assert_eq!(out.len(), 4); // 0, 5, 10, 15
        assert!((out.last().unwrap().dist_m - 15.0).abs() < 1e-5);
    }
}
