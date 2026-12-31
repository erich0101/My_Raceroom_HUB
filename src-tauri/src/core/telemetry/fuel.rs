//! Live fuel strategy tracker (Section 6.3 Widget 5).
//!
//! Uses a 3-tier autonomy cascade so laps and race minutes remaining are pre-calculated
//! immediately from the garage/grid/Lap 0:
//! 1. `LiveMeasured` (`VIVO`): >= 2 consecutive clean laps in the current session.
//! 2. `HistoricalDb` (`HIST`): clean-lap average from SQLite for `(track_id, layout_id, car_id)`.
//! 3. `SimEstimate` (`EST`): RaceRoom native `$R3E` `fuel_per_lap` physics estimate.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FuelEstimateSource {
    #[default]
    None,
    SimEstimate,
    HistoricalDb,
    LiveMeasured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FuelLoadAlert {
    #[default]
    Unknown,
    Short,
    Optimal,
    Overloaded,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FuelStrategySnapshot {
    pub fuel_left_l: f32,
    pub fuel_capacity_l: f32,
    pub consecutive_clean_laps: u32,
    pub estimate_source: FuelEstimateSource,
    pub avg_fuel_per_lap_l: Option<f32>,
    pub laps_remaining: Option<i32>,
    pub laps_remaining_exact: Option<f32>,
    pub time_remaining_sec: Option<f32>,
    pub ref_lap_time_sec: Option<f32>,
    pub suggested_refuel_l: Option<f32>,
    pub race_target_label: Option<String>,
    pub race_target_laps: Option<f32>,
    pub race_fuel_required_l: Option<f32>,
    pub fuel_delta_vs_target_l: Option<f32>,
    pub fuel_extra_weight_kg: f32,
    pub load_alert: FuelLoadAlert,
}

#[derive(Debug, Default)]
pub struct FuelConsumptionTracker {
    consecutive_clean: u32,
    unlocked: bool,
    clean_burns: Vec<f32>,
    clean_lap_times_sec: Vec<f32>,
    hist_fuel_per_lap_l: Option<f32>,
    hist_avg_lap_time_sec: Option<f32>,
    hist_best_lap_time_sec: Option<f32>,
    hist_clean_laps: u32,
}

impl FuelConsumptionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.reset_live_session();
        self.hist_fuel_per_lap_l = None;
        self.hist_avg_lap_time_sec = None;
        self.hist_best_lap_time_sec = None;
        self.hist_clean_laps = 0;
    }

    pub fn reset_live_session(&mut self) {
        self.consecutive_clean = 0;
        self.unlocked = false;
        self.clean_burns.clear();
        self.clean_lap_times_sec.clear();
    }

    pub fn set_historical_seed(
        &mut self,
        avg_fuel_l: Option<f32>,
        avg_lap_time_sec: Option<f32>,
        best_lap_time_sec: Option<f32>,
        clean_laps: u32,
    ) {
        self.hist_fuel_per_lap_l = avg_fuel_l.filter(|&v| v.is_finite() && v > 0.05);
        self.hist_avg_lap_time_sec = avg_lap_time_sec.filter(|&t| t.is_finite() && t > 1.0);
        self.hist_best_lap_time_sec = best_lap_time_sec.filter(|&t| t.is_finite() && t > 1.0);
        self.hist_clean_laps = clean_laps;
    }

    pub fn record_completed_lap(
        &mut self,
        is_valid: bool,
        is_outlap: bool,
        is_inlap: bool,
        fuel_used_l: Option<f32>,
    ) {
        self.record_completed_lap_with_time(is_valid, is_outlap, is_inlap, fuel_used_l, None);
    }

    pub fn record_completed_lap_with_time(
        &mut self,
        is_valid: bool,
        is_outlap: bool,
        is_inlap: bool,
        fuel_used_l: Option<f32>,
        lap_time_sec: Option<f32>,
    ) {
        let valid_burn = fuel_used_l.filter(|&u| u.is_finite() && u > 0.05);
        if is_valid && !is_outlap && !is_inlap {
            if let Some(burn) = valid_burn {
                self.consecutive_clean += 1;
                self.clean_burns.push(burn);
                if let Some(t) = lap_time_sec.filter(|&t| t.is_finite() && t > 1.0) {
                    self.clean_lap_times_sec.push(t);
                }
                if self.consecutive_clean >= 2 {
                    self.unlocked = true;
                }
                return;
            }
        }
        // Reset consecutive clean streak; live average stays locked until 2 consecutive clean laps occur.
        self.consecutive_clean = 0;
    }

    pub fn record_teleport_or_abort(&mut self) {
        self.consecutive_clean = 0;
    }

    /// Returns the live unlocked average fuel burn per lap (requires >= 2 consecutive clean laps).
    pub fn avg_fuel_per_lap(&self) -> Option<f32> {
        if !self.unlocked || self.clean_burns.is_empty() {
            return None;
        }
        let sum: f32 = self.clean_burns.iter().sum();
        let avg = sum / self.clean_burns.len() as f32;
        (avg.is_finite() && avg > 0.0).then_some(avg)
    }

    fn avg_clean_lap_time(&self) -> Option<f32> {
        if self.clean_lap_times_sec.is_empty() {
            return None;
        }
        let sum: f32 = self.clean_lap_times_sec.iter().sum();
        let avg = sum / self.clean_lap_times_sec.len() as f32;
        (avg.is_finite() && avg > 1.0).then_some(avg)
    }

    pub fn resolve_fuel_per_lap(
        &self,
        sim_fuel_per_lap_l: Option<f32>,
    ) -> (Option<f32>, FuelEstimateSource) {
        if let Some(live) = self.avg_fuel_per_lap() {
            return (Some(live), FuelEstimateSource::LiveMeasured);
        }
        if let Some(hist) = self.hist_fuel_per_lap_l {
            return (Some(hist), FuelEstimateSource::HistoricalDb);
        }
        if let Some(sim) = sim_fuel_per_lap_l.filter(|&v| v.is_finite() && v > 0.05) {
            return (Some(sim), FuelEstimateSource::SimEstimate);
        }
        (None, FuelEstimateSource::None)
    }

    pub fn resolve_ref_lap_time(
        &self,
        live_ref_lap_time_sec: f32,
        leader_best_lap_time_sec: Option<f32>,
        track_length_m: f32,
    ) -> Option<f32> {
        if let Some(avg_live) = self.avg_clean_lap_time() {
            return Some(avg_live);
        }
        if live_ref_lap_time_sec.is_finite() && live_ref_lap_time_sec > 1.0 {
            return Some(live_ref_lap_time_sec);
        }
        if let Some(hist_time) = self.hist_avg_lap_time_sec.or(self.hist_best_lap_time_sec) {
            return Some(hist_time);
        }
        if let Some(leader) = leader_best_lap_time_sec.filter(|&t| t.is_finite() && t > 1.0) {
            return Some(leader);
        }
        if track_length_m.is_finite() && track_length_m > 100.0 {
            return Some(track_length_m / 43.0);
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn snapshot(
        &self,
        fuel_left_l: f32,
        fuel_capacity_l: f32,
        session_length_format: i32,
        session_time_remaining_sec: f32,
        number_of_laps: i32,
        completed_laps: i32,
        lap_distance_fraction: f32,
        ref_lap_time_sec: f32,
    ) -> FuelStrategySnapshot {
        self.snapshot_with_estimates(
            fuel_left_l,
            fuel_capacity_l,
            session_length_format,
            session_time_remaining_sec,
            number_of_laps,
            completed_laps,
            lap_distance_fraction,
            ref_lap_time_sec,
            None,
            None,
            0.0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn snapshot_with_estimates(
        &self,
        fuel_left_l: f32,
        fuel_capacity_l: f32,
        session_length_format: i32,
        session_time_remaining_sec: f32,
        number_of_laps: i32,
        completed_laps: i32,
        lap_distance_fraction: f32,
        ref_lap_time_sec: f32,
        sim_fuel_per_lap_l: Option<f32>,
        leader_best_lap_time_sec: Option<f32>,
        track_length_m: f32,
    ) -> FuelStrategySnapshot {
        self.snapshot_with_race_plan(
            fuel_left_l,
            fuel_capacity_l,
            2, // default unknown/race
            session_length_format,
            session_time_remaining_sec,
            number_of_laps,
            [0; 3],
            [0; 3],
            completed_laps,
            lap_distance_fraction,
            ref_lap_time_sec,
            sim_fuel_per_lap_l,
            leader_best_lap_time_sec,
            track_length_m,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn snapshot_with_race_plan(
        &self,
        fuel_left_l: f32,
        fuel_capacity_l: f32,
        session_type: i32,
        session_length_format: i32,
        session_time_remaining_sec: f32,
        number_of_laps: i32,
        race_session_laps: [i32; 3],
        race_session_minutes: [i32; 3],
        completed_laps: i32,
        lap_distance_fraction: f32,
        ref_lap_time_sec: f32,
        sim_fuel_per_lap_l: Option<f32>,
        leader_best_lap_time_sec: Option<f32>,
        track_length_m: f32,
    ) -> FuelStrategySnapshot {
        let clamped_left = fuel_left_l.max(0.0);
        let (effective_avg, estimate_source) = self.resolve_fuel_per_lap(sim_fuel_per_lap_l);
        let effective_ref_lap_time =
            self.resolve_ref_lap_time(ref_lap_time_sec, leader_best_lap_time_sec, track_length_m);

        let laps_remaining_exact = effective_avg.map(|a| clamped_left / a);
        let laps_remaining = laps_remaining_exact.map(|l| l.floor() as i32);
        let time_remaining_sec = laps_remaining_exact
            .zip(effective_ref_lap_time)
            .map(|(laps, lt)| laps * lt);

        let ref_lt_for_calc = effective_ref_lap_time.unwrap_or(0.0);
        let is_race_session = session_type == 2; // R3E_SESSION_RACE
        let planned_race_mins = race_session_minutes[0];
        let planned_race_laps = race_session_laps[0];

        // Resolve target requirement: in Practice/Qualy/Warmup prefer the upcoming Race format
        // (`race_session_minutes[0]` / `race_session_laps[0]`) so the driver can verify fuel load before the race!
        let (race_target_label, race_target_laps) = if !is_race_session
            && planned_race_mins > 0
            && ref_lt_for_calc > 1.0
        {
            let extra = if session_length_format == 2 { 1.0 } else { 0.0 };
            let laps = ((planned_race_mins as f32 * 60.0) / ref_lt_for_calc).ceil() + extra;
            let suffix = if session_length_format == 2 { "+1v" } else { "" };
            (Some(format!("Carrera {planned_race_mins}m{suffix}")), Some(laps))
        } else if !is_race_session && planned_race_laps > 0 {
            (
                Some(format!("Carrera {planned_race_laps}v")),
                Some(planned_race_laps as f32),
            )
        } else {
            let rem_curr_lap = (1.0 - lap_distance_fraction.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            if session_time_remaining_sec.is_finite()
                && session_time_remaining_sec > 0.0
                && ref_lt_for_calc > 1.0
            {
                let time_after_curr =
                    (session_time_remaining_sec - rem_curr_lap * ref_lt_for_calc).max(0.0);
                let extra = if session_length_format == 2 { 1.0 } else { 0.0 };
                let remaining_laps =
                    rem_curr_lap + (time_after_curr / ref_lt_for_calc).ceil() + extra;
                let mins_left = (session_time_remaining_sec / 60.0).ceil() as i32;
                let tag = if is_race_session { "Resta" } else { "Sesión" };
                let suffix = if session_length_format == 2 { "+1v" } else { "" };
                (Some(format!("{tag} {mins_left}m{suffix}")), Some(remaining_laps))
            } else if number_of_laps > 0 {
                let full_laps_after_curr = (number_of_laps - completed_laps - 1).max(0) as f32;
                let remaining_laps = rem_curr_lap + full_laps_after_curr;
                let tag = if is_race_session { "Resta" } else { "Sesión" };
                (
                    Some(format!("{tag} {:.0}v", remaining_laps.ceil())),
                    Some(remaining_laps),
                )
            } else {
                (None, None)
            }
        };

        let race_fuel_required_l = effective_avg.zip(race_target_laps).map(|(a, l)| l * a);
        let fuel_delta_vs_target_l = race_fuel_required_l.map(|req| clamped_left - req);
        let suggested_refuel_l = fuel_delta_vs_target_l.map(|delta| (-delta).max(0.0));
        let fuel_extra_weight_kg = fuel_delta_vs_target_l
            .map(|d| d.max(0.0) * 0.75)
            .unwrap_or(0.0);

        let load_alert = match (effective_avg, fuel_delta_vs_target_l) {
            (Some(a), Some(delta)) if a > 0.05 => {
                if delta < -0.3 {
                    FuelLoadAlert::Short
                } else if delta > (a * 2.0).max(5.0) {
                    FuelLoadAlert::Overloaded
                } else {
                    FuelLoadAlert::Optimal
                }
            }
            _ => FuelLoadAlert::Unknown,
        };

        FuelStrategySnapshot {
            fuel_left_l: clamped_left,
            fuel_capacity_l: fuel_capacity_l.max(0.0),
            consecutive_clean_laps: self.consecutive_clean,
            estimate_source,
            avg_fuel_per_lap_l: effective_avg,
            laps_remaining,
            laps_remaining_exact,
            time_remaining_sec,
            ref_lap_time_sec: effective_ref_lap_time,
            suggested_refuel_l,
            race_target_label,
            race_target_laps,
            race_fuel_required_l,
            fuel_delta_vs_target_l,
            fuel_extra_weight_kg,
            load_alert,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocks_only_after_two_consecutive_clean_laps() {
        let mut tracker = FuelConsumptionTracker::new();
        assert_eq!(tracker.avg_fuel_per_lap(), None);

        // Lap 1 clean -> still locked (1/2)
        tracker.record_completed_lap(true, false, false, Some(2.80));
        assert_eq!(tracker.avg_fuel_per_lap(), None);

        // Lap 2 invalid -> resets streak to 0!
        tracker.record_completed_lap(false, false, false, Some(2.50));
        assert_eq!(tracker.avg_fuel_per_lap(), None);

        // Lap 3 clean -> still locked (1/2)
        tracker.record_completed_lap(true, false, false, Some(2.90));
        assert_eq!(tracker.avg_fuel_per_lap(), None);

        // Lap 4 clean -> UNLOCKED! (2 consecutive clean laps)
        tracker.record_completed_lap(true, false, false, Some(2.85));
        let avg = tracker.avg_fuel_per_lap().expect("Expected unlocked average");
        // Clean burns recorded: 2.80, 2.90, 2.85 -> mean = 2.85
        assert!((avg - 2.85).abs() < 1e-4);

        let snap_time = tracker.snapshot(20.0, 100.0, 0, 900.0, -1, 4, 0.5, 90.0);
        // 20 / 2.85 = 7.017 -> floor = 7 whole laps
        assert_eq!(snap_time.estimate_source, FuelEstimateSource::LiveMeasured);
        assert_eq!(snap_time.laps_remaining, Some(7));
        // remaining = 0.5 + ceil((900 - 45)/90) = 0.5 + 10 = 10.5 laps -> 10.5 * 2.85 - 20 = 9.925 L
        let refuel = snap_time.suggested_refuel_l.unwrap();
        assert!((refuel - 9.925).abs() < 0.05, "unexpected refuel: {refuel}");

        let snap_laps = tracker.snapshot(10.0, 100.0, 1, -1.0, 10, 4, 0.5, 90.0);
        // remaining = 0.5 + (10 - 4 - 1) = 5.5 laps -> 5.5 * 2.85 - 10 = 5.675 L
        let refuel_laps = snap_laps.suggested_refuel_l.unwrap();
        assert!((refuel_laps - 5.675).abs() < 0.05);
    }

    #[test]
    fn three_tier_cascade_and_lap_zero_time_projection() {
        let mut tracker = FuelConsumptionTracker::new();

        // Tier 3: SimEstimate (`EST`) on brand-new combo with track-length pace fallback
        let sim_snap = tracker.snapshot_with_estimates(
            30.0,
            100.0,
            0,
            1800.0,
            -1,
            0,
            0.0,
            0.0,
            Some(3.0),
            None,
            4300.0, // 4300 / 43.0 = 100.0 s/lap fallback
        );
        assert_eq!(sim_snap.estimate_source, FuelEstimateSource::SimEstimate);
        assert!((sim_snap.avg_fuel_per_lap_l.unwrap() - 3.0).abs() < 1e-4);
        assert_eq!(sim_snap.laps_remaining, Some(10));
        assert!((sim_snap.laps_remaining_exact.unwrap() - 10.0).abs() < 1e-4);
        assert!((sim_snap.ref_lap_time_sec.unwrap() - 100.0).abs() < 1e-3);
        assert!((sim_snap.time_remaining_sec.unwrap() - 1000.0).abs() < 1e-2);
        // Pre-race refuel on Lap 0 for 1800 s (18 laps * 3.0 - 30.0 = 24.0 L)
        assert!((sim_snap.suggested_refuel_l.unwrap() - 24.0).abs() < 0.05);

        // Tier 2: HistoricalDb (`HIST`) overrides SimEstimate immediately on Lap 0
        tracker.set_historical_seed(Some(2.5), Some(90.0), Some(89.2), 5);
        let hist_snap = tracker.snapshot_with_estimates(
            25.0,
            100.0,
            0,
            1800.0,
            -1,
            0,
            0.0,
            0.0,
            Some(3.0),
            Some(88.0),
            4300.0,
        );
        assert_eq!(hist_snap.estimate_source, FuelEstimateSource::HistoricalDb);
        assert!((hist_snap.avg_fuel_per_lap_l.unwrap() - 2.5).abs() < 1e-4);
        assert!((hist_snap.ref_lap_time_sec.unwrap() - 90.0).abs() < 1e-3);
        assert_eq!(hist_snap.laps_remaining, Some(10));
        assert!((hist_snap.time_remaining_sec.unwrap() - 900.0).abs() < 1e-2);

        // 1 clean lap is not enough to override HIST with VIVO
        tracker.record_completed_lap_with_time(true, false, false, Some(2.0), Some(80.0));
        let after_one = tracker.snapshot_with_estimates(
            20.0,
            100.0,
            0,
            1800.0,
            -1,
            1,
            0.0,
            0.0,
            Some(3.0),
            None,
            4300.0,
        );
        assert_eq!(after_one.estimate_source, FuelEstimateSource::HistoricalDb);
        assert!((after_one.avg_fuel_per_lap_l.unwrap() - 2.5).abs() < 1e-4);

        // Tier 1: 2 consecutive clean laps unlock LiveMeasured (`VIVO`) and override HIST
        tracker.record_completed_lap_with_time(true, false, false, Some(2.0), Some(80.0));
        let live_snap = tracker.snapshot_with_estimates(
            20.0,
            100.0,
            0,
            1800.0,
            -1,
            2,
            0.0,
            0.0,
            Some(3.0),
            None,
            4300.0,
        );
        assert_eq!(live_snap.estimate_source, FuelEstimateSource::LiveMeasured);
        assert!((live_snap.avg_fuel_per_lap_l.unwrap() - 2.0).abs() < 1e-4);
        assert!((live_snap.ref_lap_time_sec.unwrap() - 80.0).abs() < 1e-3);
        assert_eq!(live_snap.laps_remaining, Some(10));
        assert!((live_snap.time_remaining_sec.unwrap() - 800.0).abs() < 1e-2);

        // reset_live_session preserves historical seed
        tracker.reset_live_session();
        let after_reset = tracker.snapshot_with_estimates(
            25.0,
            100.0,
            0,
            1800.0,
            -1,
            0,
            0.0,
            0.0,
            Some(3.0),
            None,
            4300.0,
        );
        assert_eq!(after_reset.estimate_source, FuelEstimateSource::HistoricalDb);
        assert!((after_reset.avg_fuel_per_lap_l.unwrap() - 2.5).abs() < 1e-4);
    }

    #[test]
    fn practice_mode_alerts_short_optimal_and_overloaded_for_upcoming_race() {
        let tracker = FuelConsumptionTracker::new();
        // 30-min + 1-lap race at 90s/lap -> 20 + 1 = 21 laps * 3.0 L = 63.0 L required
        let short_snap = tracker.snapshot_with_race_plan(
            45.0,
            100.0,
            0, // Practice
            2, // Time + 1 lap
            600.0,
            -1,
            [0; 3],
            [30, 0, 0],
            0,
            0.0,
            90.0,
            Some(3.0),
            None,
            3629.0,
        );
        assert_eq!(short_snap.race_target_label.as_deref(), Some("Carrera 30m+1v"));
        assert_eq!(short_snap.load_alert, FuelLoadAlert::Short);
        assert!((short_snap.race_fuel_required_l.unwrap() - 63.0).abs() < 0.1);
        assert!((short_snap.fuel_delta_vs_target_l.unwrap() - (-18.0)).abs() < 0.1);

        let opt_snap = tracker.snapshot_with_race_plan(
            66.0,
            100.0,
            0,
            2,
            600.0,
            -1,
            [0; 3],
            [30, 0, 0],
            0,
            0.0,
            90.0,
            Some(3.0),
            None,
            3629.0,
        );
        assert_eq!(opt_snap.load_alert, FuelLoadAlert::Optimal);

        // Lap-based race (15 laps * 3.0 L = 45.0 L), loaded with 75.0 L -> Overloaded (+30 L, +22.5 kg)
        let over_snap = tracker.snapshot_with_race_plan(
            75.0,
            100.0,
            0,
            1, // Laps format
            600.0,
            -1,
            [15, 0, 0],
            [0; 3],
            0,
            0.0,
            90.0,
            Some(3.0),
            None,
            3629.0,
        );
        assert_eq!(over_snap.race_target_label.as_deref(), Some("Carrera 15v"));
        assert_eq!(over_snap.load_alert, FuelLoadAlert::Overloaded);
        assert!((over_snap.fuel_extra_weight_kg - 22.5).abs() < 0.2);
    }
}
