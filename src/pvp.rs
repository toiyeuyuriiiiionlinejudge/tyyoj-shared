//! Shared PvP Arena 1v1 rules, tiebreaker resolution, matchmaking tolerance,
//! and Daily Check-In 7-day streak calculations.

use serde::{Deserialize, Serialize};

pub const DEFAULT_PVP_ENABLED: bool = true;
pub const DEFAULT_CHECKIN_ENABLED: bool = true;
pub const DEFAULT_PVP_1V1_STAKE_POINTS: i32 = 20;
pub const DEFAULT_PVP_1V1_DRAW_PENALTY_POINTS: i32 = 5;
pub const DEFAULT_PVP_1V1_DURATION_SECS: i32 = 3600;
pub const DEFAULT_PVP_DISCONNECT_GRACE_SECS: i32 = 300;
pub const DEFAULT_PVP_WRONG_SUB_PENALTY_SECS: i32 = 300;
pub const DEFAULT_PVP_READY_CHECK_SECS: i32 = 15;
pub const DEFAULT_PVP_READY_PENALTY_BASE_SECS: i32 = 15;
pub const DEFAULT_PVP_READY_PENALTY_MAX_SECS: i32 = 86_400;
pub const DEFAULT_DAILY_CHECKIN_REWARDS: [i32; 7] = [10, 15, 20, 25, 30, 40, 60];

fn default_checkin_enabled() -> bool {
    DEFAULT_CHECKIN_ENABLED
}
fn default_ready_check_secs() -> i32 {
    DEFAULT_PVP_READY_CHECK_SECS
}
fn default_ready_penalty_base_secs() -> i32 {
    DEFAULT_PVP_READY_PENALTY_BASE_SECS
}
fn default_ready_penalty_max_secs() -> i32 {
    DEFAULT_PVP_READY_PENALTY_MAX_SECS
}

/// Configurable PvP Arena and Daily Check-In economic parameters.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PvpSettings {
    pub enabled: bool,
    #[serde(default = "default_checkin_enabled")]
    pub checkin_enabled: bool,
    pub stake_points: i32,
    pub draw_penalty_points: i32,
    pub duration_secs: i32,
    pub disconnect_grace_secs: i32,
    pub wrong_sub_penalty_secs: i32,
    #[serde(default = "default_ready_check_secs")]
    pub ready_check_secs: i32,
    #[serde(default = "default_ready_penalty_base_secs")]
    pub ready_penalty_base_secs: i32,
    #[serde(default = "default_ready_penalty_max_secs")]
    pub ready_penalty_max_secs: i32,
    pub daily_checkin_rewards: [i32; 7],
}

impl Default for PvpSettings {
    fn default() -> Self {
        Self {
            enabled: DEFAULT_PVP_ENABLED,
            checkin_enabled: DEFAULT_CHECKIN_ENABLED,
            stake_points: DEFAULT_PVP_1V1_STAKE_POINTS,
            draw_penalty_points: DEFAULT_PVP_1V1_DRAW_PENALTY_POINTS,
            duration_secs: DEFAULT_PVP_1V1_DURATION_SECS,
            disconnect_grace_secs: DEFAULT_PVP_DISCONNECT_GRACE_SECS,
            wrong_sub_penalty_secs: DEFAULT_PVP_WRONG_SUB_PENALTY_SECS,
            ready_check_secs: DEFAULT_PVP_READY_CHECK_SECS,
            ready_penalty_base_secs: DEFAULT_PVP_READY_PENALTY_BASE_SECS,
            ready_penalty_max_secs: DEFAULT_PVP_READY_PENALTY_MAX_SECS,
            daily_checkin_rewards: DEFAULT_DAILY_CHECKIN_REWARDS,
        }
    }
}

impl PvpSettings {
    /// Validates economic and timing invariants (`0 <= draw_penalty < stake_points`, ready penalty bounds).
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=10_000).contains(&self.stake_points) {
            return Err("pvp_1v1_stake_points must be between 1 and 10000.".to_string());
        }
        if self.draw_penalty_points < 0 || self.draw_penalty_points >= self.stake_points {
            return Err(
                "pvp_1v1_draw_penalty_points must be >= 0 and strictly less than pvp_1v1_stake_points."
                    .to_string(),
            );
        }
        if !(60..=86_400).contains(&self.duration_secs) {
            return Err("pvp_1v1_duration_secs must be between 60 and 86400.".to_string());
        }
        if !(10..=3_600).contains(&self.disconnect_grace_secs) {
            return Err("pvp_disconnect_grace_secs must be between 10 and 3600.".to_string());
        }
        if !(0..=3_600).contains(&self.wrong_sub_penalty_secs) {
            return Err("pvp_wrong_sub_penalty_secs must be between 0 and 3600.".to_string());
        }
        if !(5..=300).contains(&self.ready_check_secs) {
            return Err("pvp_ready_check_secs must be between 5 and 300.".to_string());
        }
        if !(5..=86_400).contains(&self.ready_penalty_base_secs) {
            return Err("pvp_ready_penalty_base_secs must be between 5 and 86400.".to_string());
        }
        if self.ready_penalty_max_secs < self.ready_penalty_base_secs
            || self.ready_penalty_max_secs > 86_400
        {
            return Err(
                "pvp_ready_penalty_max_secs must be between pvp_ready_penalty_base_secs and 86400."
                    .to_string(),
            );
        }
        if self
            .daily_checkin_rewards
            .iter()
            .any(|&v| !(1..=10_000).contains(&v))
        {
            return Err(
                "Each day in daily_checkin_rewards must be between 1 and 10000.".to_string(),
            );
        }
        Ok(())
    }
}

/// Computes `(new_daily_miss_count, penalty_secs)` for declining or timing out on ready-check.
/// Formula: `min(max_secs, base_secs * new_daily_miss_count)`.
pub fn compute_ready_check_penalty(
    same_day_as_prev_miss: bool,
    prev_miss_count: i32,
    base_secs: i32,
    max_secs: i32,
) -> (i32, i64) {
    let new_count = if same_day_as_prev_miss {
        prev_miss_count.max(0).saturating_add(1)
    } else {
        1
    };
    let safe_base = i64::from(base_secs.max(1));
    let safe_max = i64::from(max_secs.max(base_secs.max(1)));
    let raw = safe_base.saturating_mul(i64::from(new_count));
    (new_count, raw.min(safe_max))
}

/// Computes rounded win rate percentage (`0.0..=100.0`) from PvP W/L/D counts.
pub fn calc_win_rate_pct(wins: i32, losses: i32, draws: i32) -> f64 {
    let total = wins.max(0) + losses.max(0) + draws.max(0);
    if total <= 0 {
        return 0.0;
    }
    ((wins.max(0) as f64 / total as f64) * 1000.0).round() / 10.0
}

/// Computes effective display streak in UTC+7 (`Asia/Ho_Chi_Minh`) from `days_since_last`:
/// `Some(0)` means checked in today, `Some(1)` checked in yesterday, anything else breaks the streak.
pub fn effective_checkin_display_streak(days_since_last: Option<i64>, stored_streak: i32) -> i32 {
    match days_since_last {
        Some(0) | Some(1) => stored_streak.max(0),
        _ => 0,
    }
}

/// Computes `(next_cycle_day, today_reward)` when rendering check-in status (`1..=7`).
pub fn preview_checkin_reward(
    days_since_last: Option<i64>,
    stored_streak: i32,
    rewards_7d: &[i32; 7],
) -> (i32, i32) {
    let eff = effective_checkin_display_streak(days_since_last, stored_streak);
    let next_streak = match days_since_last {
        Some(0) => eff.max(1),
        Some(1) => eff + 1,
        _ => 1,
    };
    let cycle_day = ((next_streak - 1).rem_euclid(7) + 1) as usize;
    let reward = rewards_7d[cycle_day - 1];
    (cycle_day as i32, reward)
}

/// Outcome of claiming today's Daily Check-In.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckinClaimResult {
    pub new_streak: i32,
    pub new_best_streak: i32,
    pub cycle_day: i32,
    pub points_awarded: i32,
}

/// Computes Daily Check-In claim increments or rejects duplicate same-day claims (`days_since_last == Some(0)`).
pub fn compute_checkin_claim(
    days_since_last: Option<i64>,
    stored_streak: i32,
    stored_best_streak: i32,
    rewards_7d: &[i32; 7],
) -> Result<CheckinClaimResult, &'static str> {
    if days_since_last == Some(0) {
        return Err("Already checked in today.");
    }
    let new_streak = match days_since_last {
        Some(1) => stored_streak.max(0) + 1,
        _ => 1,
    };
    let new_best_streak = stored_best_streak.max(new_streak);
    let cycle_day = ((new_streak - 1).rem_euclid(7) + 1) as usize;
    let points_awarded = rewards_7d[cycle_day - 1];
    Ok(CheckinClaimResult {
        new_streak,
        new_best_streak,
        cycle_day: cycle_day as i32,
        points_awarded,
    })
}

/// Computes target problem rating (`None` means pick any eligible public problem randomly).
pub fn compute_average_target_rating(
    rating_a: i32,
    rating_b: i32,
    solved_avg_rating: Option<f64>,
) -> Option<i32> {
    let r1 = rating_a.max(0);
    let r2 = rating_b.max(0);
    let avg = (r1 as f64 + r2 as f64) / 2.0;
    if avg <= 0.0 {
        solved_avg_rating
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.round() as i32)
    } else {
        Some(avg.round() as i32)
    }
}

/// Dynamic matchmaking rating tolerance widening every 10 seconds and becoming unbounded at `>= 30s`.
pub fn matchmaking_rating_tolerance(wait_secs: i64) -> Option<i32> {
    let elapsed = wait_secs.max(0);
    if elapsed >= 30 {
        None
    } else {
        Some(200 + 200 * ((elapsed / 10) as i32))
    }
}

/// Checks whether two waiting players satisfy mutual rating compatibility based on longest queue wait.
pub fn is_queue_pair_compatible(
    rating_a: i32,
    wait_secs_a: i64,
    rating_b: i32,
    wait_secs_b: i64,
) -> bool {
    let max_wait = wait_secs_a.max(wait_secs_b);
    match matchmaking_rating_tolerance(max_wait) {
        None => true,
        Some(tol) => (rating_a - rating_b).abs() <= tol,
    }
}

/// Participant stats evaluated during 1-hour timeout tiebreaker resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PvpTiebreakParticipant {
    pub user_id: i64,
    pub best_score: f64,
    pub best_score_at_ms: Option<i64>,
    pub submission_count: i32,
    pub penalty_secs: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PvpTimeoutOutcome {
    Winner(i64),
    Draw,
}

/// Resolves 1v1 timeout outcome strictly following:
/// 1) Higher `best_score`
/// 2) Earlier `best_score_at_ms` (when `best_score > 0`)
/// 3) Fewer `submission_count`
/// 4) Lower `penalty_secs`
pub fn resolve_pvp_timeout_winner(
    a: PvpTiebreakParticipant,
    b: PvpTiebreakParticipant,
) -> PvpTimeoutOutcome {
    if (a.best_score - b.best_score).abs() > 1e-9 {
        return if a.best_score > b.best_score {
            PvpTimeoutOutcome::Winner(a.user_id)
        } else {
            PvpTimeoutOutcome::Winner(b.user_id)
        };
    }

    if a.best_score > 1e-9 {
        match (a.best_score_at_ms, b.best_score_at_ms) {
            (Some(ta), Some(tb)) if ta != tb => {
                return if ta < tb {
                    PvpTimeoutOutcome::Winner(a.user_id)
                } else {
                    PvpTimeoutOutcome::Winner(b.user_id)
                };
            }
            (Some(_), None) => return PvpTimeoutOutcome::Winner(a.user_id),
            (None, Some(_)) => return PvpTimeoutOutcome::Winner(b.user_id),
            _ => {}
        }
    }

    if a.submission_count != b.submission_count {
        return if a.submission_count < b.submission_count {
            PvpTimeoutOutcome::Winner(a.user_id)
        } else {
            PvpTimeoutOutcome::Winner(b.user_id)
        };
    }

    if a.penalty_secs != b.penalty_secs {
        return if a.penalty_secs < b.penalty_secs {
            PvpTimeoutOutcome::Winner(a.user_id)
        } else {
            PvpTimeoutOutcome::Winner(b.user_id)
        };
    }

    PvpTimeoutOutcome::Draw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_validation_enforces_draw_penalty_less_than_stake() {
        let mut cfg = PvpSettings::default();
        assert!(cfg.validate().is_ok());

        cfg.draw_penalty_points = cfg.stake_points;
        assert!(cfg.validate().is_err());

        cfg.draw_penalty_points = cfg.stake_points + 1;
        assert!(cfg.validate().is_err());

        cfg.draw_penalty_points = -1;
        assert!(cfg.validate().is_err());

        cfg.draw_penalty_points = 0;
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn checkin_streak_advances_wraps_and_resets() {
        let rewards = DEFAULT_DAILY_CHECKIN_REWARDS;
        let r1 = compute_checkin_claim(None, 0, 0, &rewards).unwrap();
        assert_eq!(r1.new_streak, 1);
        assert_eq!(r1.cycle_day, 1);
        assert_eq!(r1.points_awarded, 10);

        // Day 7 bonus
        let r7 = compute_checkin_claim(Some(1), 6, 6, &rewards).unwrap();
        assert_eq!(r7.new_streak, 7);
        assert_eq!(r7.cycle_day, 7);
        assert_eq!(r7.points_awarded, 60);

        // Day 8 wraps cycle day back to 1 while keeping streak = 8
        let r8 = compute_checkin_claim(Some(1), 7, 7, &rewards).unwrap();
        assert_eq!(r8.new_streak, 8);
        assert_eq!(r8.cycle_day, 1);
        assert_eq!(r8.points_awarded, 10);

        // Skipped day resets streak to 1 while preserving best_streak
        let broken = compute_checkin_claim(Some(2), 8, 8, &rewards).unwrap();
        assert_eq!(broken.new_streak, 1);
        assert_eq!(broken.new_best_streak, 8);
        assert_eq!(broken.cycle_day, 1);

        // Same day fails
        assert!(compute_checkin_claim(Some(0), 1, 8, &rewards).is_err());
    }

    #[test]
    fn target_rating_and_tolerance_behavior() {
        assert_eq!(compute_average_target_rating(0, 0, None), None);
        assert_eq!(
            compute_average_target_rating(0, 0, Some(1350.4)),
            Some(1350)
        );
        assert_eq!(
            compute_average_target_rating(1200, 1600, Some(900.0)),
            Some(1400)
        );
        assert_eq!(compute_average_target_rating(0, 1200, None), Some(600));

        assert_eq!(matchmaking_rating_tolerance(0), Some(200));
        assert_eq!(matchmaking_rating_tolerance(10), Some(400));
        assert_eq!(matchmaking_rating_tolerance(29), Some(600));
        assert_eq!(matchmaking_rating_tolerance(30), None);
        assert!(is_queue_pair_compatible(800, 30, 2400, 0));
    }

    #[test]
    fn timeout_tiebreaker_cascade() {
        let base_a = PvpTiebreakParticipant {
            user_id: 1,
            best_score: 50.0,
            best_score_at_ms: Some(1_000_000),
            submission_count: 3,
            penalty_secs: 600,
        };
        let mut base_b = base_a;
        base_b.user_id = 2;

        // Equal on all 4 -> Draw
        assert_eq!(
            resolve_pvp_timeout_winner(base_a, base_b),
            PvpTimeoutOutcome::Draw
        );

        // 4) Lower penalty wins
        base_b.penalty_secs = 300;
        assert_eq!(
            resolve_pvp_timeout_winner(base_a, base_b),
            PvpTimeoutOutcome::Winner(2)
        );

        // 3) Fewer submissions beats lower penalty
        base_b.submission_count = 4;
        assert_eq!(
            resolve_pvp_timeout_winner(base_a, base_b),
            PvpTimeoutOutcome::Winner(1)
        );

        // 2) Earlier best_score_at beats fewer submissions
        base_b.best_score_at_ms = Some(900_000);
        assert_eq!(
            resolve_pvp_timeout_winner(base_a, base_b),
            PvpTimeoutOutcome::Winner(2)
        );

        // 1) Higher best_score beats everything
        let mut high_a = base_a;
        high_a.best_score = 70.0;
        assert_eq!(
            resolve_pvp_timeout_winner(high_a, base_b),
            PvpTimeoutOutcome::Winner(1)
        );

        // Zero-point equal submissions skip best_score_at and check submission_count
        let zero_a = PvpTiebreakParticipant {
            user_id: 1,
            best_score: 0.0,
            best_score_at_ms: Some(100),
            submission_count: 2,
            penalty_secs: 300,
        };
        let zero_b = PvpTiebreakParticipant {
            user_id: 2,
            best_score: 0.0,
            best_score_at_ms: Some(500),
            submission_count: 1,
            penalty_secs: 0,
        };
        assert_eq!(
            resolve_pvp_timeout_winner(zero_a, zero_b),
            PvpTimeoutOutcome::Winner(2)
        );
    }

    #[test]
    fn ready_check_linear_daily_penalty_and_cap() {
        assert_eq!(compute_ready_check_penalty(false, 4, 15, 86_400), (1, 15));
        assert_eq!(compute_ready_check_penalty(true, 1, 15, 86_400), (2, 30));
        assert_eq!(compute_ready_check_penalty(true, 2, 15, 86_400), (3, 45));
        assert_eq!(
            compute_ready_check_penalty(true, 9999, 15, 86_400),
            (10_000, 86_400)
        );
        assert_eq!(calc_win_rate_pct(3, 1, 0), 75.0);
        assert_eq!(calc_win_rate_pct(0, 0, 0), 0.0);
    }
}
