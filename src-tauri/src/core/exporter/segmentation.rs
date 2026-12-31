//! Geometric circuit segmentation by braking/speed derivative and per-lap metric evaluation
//! (Sections 2.5, 5.1 `segments_cache`, and 8.2 `segments_analysis`).

use serde::{Deserialize, Serialize};

use crate::core::telemetry::normalizer::NormalizedLapSample;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentDefinition {
    pub segment_index: usize,
    pub segment_id: String,
    pub is_corner: bool,
    pub start_dist_m: f32,
    pub end_dist_m: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LapSegmentMetrics {
    pub segment_index: i32,
    pub segment_id: String,
    pub is_corner: bool,
    pub start_dist_m: f32,
    pub end_dist_m: f32,
    pub elapsed_time_sec: f32,
    pub entry_speed_kmh: f32,
    pub min_speed_kmh: f32,
    pub exit_speed_kmh: f32,
    pub brake_start_dist_m: Option<f32>,
    pub throttle_full_dist_m: Option<f32>,
    pub throttle_full_delay_m: f32,
    pub entry_brake_pct_avg: f32,
    pub coasting_time_sec: f32,
    pub coasting_pct: f32,
    pub avg_tyre_temp_c: f32,
    pub tyre_temp_peak_c_fl: f32,
    pub tyre_temp_peak_c_fr: f32,
    pub tyre_temp_peak_c_rl: f32,
    pub tyre_temp_peak_c_rr: f32,
    pub brake_temp_peak_c_front: f32,
    pub g_lat_peak: f32,
    pub g_lon_min: f32,
}

fn smooth_speeds(samples: &[NormalizedLapSample]) -> Vec<f32> {
    let n = samples.len();
    if n < 3 {
        return samples.iter().map(|s| s.speed_kmh).collect();
    }
    let mut out = Vec::with_capacity(n);
    out.push(samples[0].speed_kmh);
    for i in 1..(n - 1) {
        out.push(
            0.25 * samples[i - 1].speed_kmh
                + 0.50 * samples[i].speed_kmh
                + 0.25 * samples[i + 1].speed_kmh,
        );
    }
    out.push(samples[n - 1].speed_kmh);
    out
}

/// Builds uniform fallback segments (200 m intervals) when no clear braking/corner zones exist.
fn uniform_segments(track_length_m: f32, chunk_m: f32) -> Vec<SegmentDefinition> {
    let mut out = Vec::new();
    let mut start = 0.0f32;
    let mut idx = 0usize;
    while start < track_length_m - 1.0 {
        let end = (start + chunk_m).min(track_length_m);
        out.push(SegmentDefinition {
            segment_index: idx,
            segment_id: format!("SEG_{}", idx + 1),
            is_corner: false,
            start_dist_m: start,
            end_dist_m: end,
        });
        idx += 1;
        start = end;
    }
    out
}

/// Detects geometric corner and straight segments along `[0.0, track_length_m]` from a
/// baseline lap's 5m-normalized samples using brake pressure and speed-derivative gradients.
pub fn detect_track_segments(
    samples: &[NormalizedLapSample],
    track_length_m: f32,
) -> Vec<SegmentDefinition> {
    if samples.len() < 12 || !track_length_m.is_finite() || track_length_m <= 50.0 {
        return uniform_segments(track_length_m.max(10.0), 200.0);
    }

    let smoothed = smooth_speeds(samples);
    let n = samples.len();

    // Mark active deceleration/cornering samples.
    let mut active = vec![false; n];
    for i in 0..n {
        let dv = if i + 1 < n {
            smoothed[i + 1] - smoothed[i]
        } else {
            0.0
        };
        let high_brake = samples[i].brake_pct >= 12.0;
        let decel = dv < -0.55;
        let high_lat = samples[i].g_lat.abs() >= 0.85;
        active[i] = high_brake || decel || high_lat;
    }

    // Group contiguous active indices into raw corner spans and merge gaps < 55 m.
    let mut raw_zones: Vec<(f32, f32)> = Vec::new();
    let mut i = 0usize;
    while i < n {
        if !active[i] {
            i += 1;
            continue;
        }
        let start_idx = i;
        while i < n && active[i] {
            i += 1;
        }
        let end_idx = (i - 1).min(n - 1);
        let z_start = samples[start_idx].dist_m;
        let z_end = samples[end_idx].dist_m;

        // Require meaningful speed drop (>= 12 km/h) or sustained corner length (>= 25 m).
        let entry_v = smoothed[start_idx];
        let min_v = smoothed[start_idx..=end_idx]
            .iter()
            .copied()
            .fold(entry_v, f32::min);
        if (entry_v - min_v) >= 12.0 || (z_end - z_start) >= 25.0 {
            if let Some(last) = raw_zones.last_mut() {
                if z_start - last.1 < 55.0 {
                    last.1 = z_end;
                    continue;
                }
            }
            raw_zones.push((z_start, z_end));
        }
    }

    if raw_zones.is_empty() {
        return uniform_segments(track_length_m, 200.0);
    }

    // Expand corner envelopes (-25m entry, +35m exit) without overlapping neighbors.
    let mut corners: Vec<(f32, f32)> = Vec::with_capacity(raw_zones.len());
    for (zs, ze) in raw_zones {
        let mut s = (zs - 25.0).max(0.0);
        let e = (ze + 35.0).min(track_length_m);
        if let Some(prev) = corners.last_mut() {
            if s < prev.1 {
                let mid = (prev.1 + zs) * 0.5;
                prev.1 = mid.max(prev.0 + 10.0);
                s = prev.1;
            }
        }
        if e > s + 10.0 {
            corners.push((s, e));
        }
    }

    // Assemble ordered non-overlapping segments covering [0, track_length_m].
    let mut defs: Vec<SegmentDefinition> = Vec::new();
    let mut cursor = 0.0f32;
    let mut turn_num = 1usize;
    let mut straight_num = 1usize;

    let push_straight = |defs: &mut Vec<SegmentDefinition>,
                         s_num: &mut usize,
                         from: f32,
                         to: f32| {
        let gap = to - from;
        if gap < 80.0 {
            if let Some(last) = defs.last_mut() {
                last.end_dist_m = to;
            } else {
                defs.push(SegmentDefinition {
                    segment_index: defs.len(),
                    segment_id: format!("S{}_Straight_{}", *s_num, *s_num),
                    is_corner: false,
                    start_dist_m: from,
                    end_dist_m: to,
                });
                *s_num += 1;
            }
            return;
        }
        let chunks = if gap > 280.0 {
            (gap / 220.0).ceil() as usize
        } else {
            1
        };
        let chunk_len = gap / chunks as f32;
        for c in 0..chunks {
            let cs = from + c as f32 * chunk_len;
            let ce = if c + 1 == chunks {
                to
            } else {
                from + (c + 1) as f32 * chunk_len
            };
            let idx = defs.len();
            defs.push(SegmentDefinition {
                segment_index: idx,
                segment_id: format!("S{}_Straight_{}", *s_num, *s_num),
                is_corner: false,
                start_dist_m: cs,
                end_dist_m: ce,
            });
            *s_num += 1;
        }
    };

    for (cs, ce) in corners {
        if cs > cursor + 1.0 {
            push_straight(&mut defs, &mut straight_num, cursor, cs);
        }
        let seg_start = defs.last().map(|d| d.end_dist_m).unwrap_or(cs);
        if ce > seg_start + 5.0 {
            let idx = defs.len();
            defs.push(SegmentDefinition {
                segment_index: idx,
                segment_id: format!("T{turn_num}_Turn_{turn_num}"),
                is_corner: true,
                start_dist_m: seg_start,
                end_dist_m: ce,
            });
            turn_num += 1;
            cursor = ce;
        }
    }

    if cursor < track_length_m - 1.0 {
        push_straight(&mut defs, &mut straight_num, cursor, track_length_m);
    }

    // Re-index cleanly
    for (idx, d) in defs.iter_mut().enumerate() {
        d.segment_index = idx;
    }

    defs
}

/// Evaluates telemetry metrics for a lap across a fixed set of geometric segment boundaries.
pub fn evaluate_segment_metrics(
    samples: &[NormalizedLapSample],
    defs: &[SegmentDefinition],
) -> Vec<LapSegmentMetrics> {
    if samples.is_empty() || defs.is_empty() {
        return Vec::new();
    }

    let mut results = Vec::with_capacity(defs.len());

    for def in defs {
        let slice: Vec<&NormalizedLapSample> = samples
            .iter()
            .filter(|s| s.dist_m >= def.start_dist_m && s.dist_m <= def.end_dist_m)
            .collect();

        let fallback = samples
            .iter()
            .min_by(|a, b| {
                (a.dist_m - def.start_dist_m)
                    .abs()
                    .partial_cmp(&(b.dist_m - def.start_dist_m).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap();

        let first = slice.first().copied().unwrap_or(fallback);
        let last = slice.last().copied().unwrap_or(fallback);

        let elapsed_time_sec = (last.time_from_lap_start_sec - first.time_from_lap_start_sec).max(0.0);
        let entry_speed_kmh = first.speed_kmh;
        let exit_speed_kmh = last.speed_kmh;

        let mut min_speed_kmh = first.speed_kmh;
        let mut apex_dist_m = first.dist_m;
        let mut brake_start_dist_m: Option<f32> = None;
        let mut brake_sum = 0.0f32;
        let mut brake_count = 0u32;
        let mut coasting_count = 0u32;
        let mut temp_sum = 0.0f32;
        let mut peak_fl = 0.0f32;
        let mut peak_fr = 0.0f32;
        let mut peak_rl = 0.0f32;
        let mut peak_rr = 0.0f32;
        let mut peak_brake_front = 0.0f32;
        let mut g_lat_peak = 0.0f32;
        let mut g_lon_min = 0.0f32;

        let count = slice.len().max(1);
        for s in &slice {
            if s.speed_kmh < min_speed_kmh {
                min_speed_kmh = s.speed_kmh;
                apex_dist_m = s.dist_m;
            }
            if brake_start_dist_m.is_none() && s.brake_pct >= 10.0 {
                brake_start_dist_m = Some(s.dist_m);
            }
            if s.brake_pct >= 5.0 {
                brake_sum += s.brake_pct;
                brake_count += 1;
            }
            if s.throttle_pct < 10.0 && s.brake_pct < 5.0 {
                coasting_count += 1;
            }
            let avg_4 = (s.tyre_temp_fl_c + s.tyre_temp_fr_c + s.tyre_temp_rl_c + s.tyre_temp_rr_c) * 0.25;
            temp_sum += avg_4;
            peak_fl = peak_fl.max(s.tyre_temp_fl_c);
            peak_fr = peak_fr.max(s.tyre_temp_fr_c);
            peak_rl = peak_rl.max(s.tyre_temp_rl_c);
            peak_rr = peak_rr.max(s.tyre_temp_rr_c);
            peak_brake_front = peak_brake_front.max(s.brake_temp_fl_c.max(s.brake_temp_fr_c));
            g_lat_peak = g_lat_peak.max(s.g_lat.abs());
            g_lon_min = g_lon_min.min(s.g_lon);
        }

        // First full-throttle point after apex
        let throttle_full_dist_m = slice
            .iter()
            .find(|s| s.dist_m >= apex_dist_m && s.throttle_pct >= 95.0)
            .map(|s| s.dist_m);
        let throttle_full_delay_m = throttle_full_dist_m
            .map(|d| (d - apex_dist_m).max(0.0))
            .unwrap_or(0.0);

        let coasting_pct = (coasting_count as f32 / count as f32) * 100.0;
        let coasting_time_sec = elapsed_time_sec * (coasting_count as f32 / count as f32);
        let entry_brake_pct_avg = if brake_count > 0 {
            brake_sum / brake_count as f32
        } else {
            0.0
        };
        let avg_tyre_temp_c = if !slice.is_empty() {
            temp_sum / slice.len() as f32
        } else {
            first.tyre_temp_fl_c
        };

        results.push(LapSegmentMetrics {
            segment_index: def.segment_index as i32,
            segment_id: def.segment_id.clone(),
            is_corner: def.is_corner,
            start_dist_m: def.start_dist_m,
            end_dist_m: def.end_dist_m,
            elapsed_time_sec,
            entry_speed_kmh,
            min_speed_kmh,
            exit_speed_kmh,
            brake_start_dist_m,
            throttle_full_dist_m,
            throttle_full_delay_m,
            entry_brake_pct_avg,
            coasting_time_sec,
            coasting_pct,
            avg_tyre_temp_c,
            tyre_temp_peak_c_fl: peak_fl,
            tyre_temp_peak_c_fr: peak_fr,
            tyre_temp_peak_c_rl: peak_rl,
            tyre_temp_peak_c_rr: peak_rr,
            brake_temp_peak_c_front: peak_brake_front,
            g_lat_peak,
            g_lon_min,
        });
    }

    results
}

/// Convenience helper computing segments and metrics for a single lap (used for `segments_cache`).
pub fn compute_lap_segments(
    samples: &[NormalizedLapSample],
    track_length_m: f32,
) -> Vec<LapSegmentMetrics> {
    let defs = detect_track_segments(samples, track_length_m);
    evaluate_segment_metrics(samples, &defs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::telemetry::mock_generator::{MockProfile, MockTelemetryGenerator, MOCK_DT_SEC};
    use crate::core::telemetry::normalizer::{interpolate_lap_samples, RawLapSample};
    use crate::core::telemetry::validator::validate_raw_frame;

    #[test]
    fn detects_corner_complexes_from_mock_nurburgring_lap() {
        let mut mock = MockTelemetryGenerator::new(MockProfile::default());
        let mut raw_samples = Vec::new();
        while mock.completed_laps() < 1 {
            let f = validate_raw_frame(&mock.next_frame(MOCK_DT_SEC)).unwrap();
            if mock.completed_laps() == 0 {
                raw_samples.push(RawLapSample::from_frame(&f));
            }
        }
        let normalized = interpolate_lap_samples(&raw_samples, 3629.0);
        let defs = detect_track_segments(&normalized, 3629.0);
        let corners = defs.iter().filter(|d| d.is_corner).count();
        assert!(
            corners >= 4,
            "Expected at least 4 detected corner zones on mock lap, got {corners}: {defs:?}"
        );

        let metrics = evaluate_segment_metrics(&normalized, &defs);
        assert_eq!(metrics.len(), defs.len());
        assert!(metrics.iter().any(|m| m.brake_start_dist_m.is_some()));
        assert!(metrics.iter().all(|m| m.elapsed_time_sec >= 0.0 && m.avg_tyre_temp_c > 40.0));
    }
}
