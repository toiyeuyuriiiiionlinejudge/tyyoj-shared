//! Elo / MMR contest rating recalculation helpers for TYYOJ rated contests.

use serde::{Deserialize, Serialize};

/// Input rating state and final standings rank for one contest participant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParticipantRating {
    /// Participant user primary key.
    pub user_id: i64,
    /// Rating prior to contest recalculation.
    pub current_rating: f64,
    /// Current volatility factor carried between rated contests.
    pub current_volatility: f64,
    /// 1-based rank achieved in final contest standings.
    pub rank: usize,
}

/// Before/after rating snapshot produced for one contest participant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatingChange {
    /// Participant user primary key.
    pub user_id: i64,
    /// Pre-contest rating.
    pub old_rating: f64,
    /// Post-contest rounded rating (clamped to >= 0).
    pub new_rating: f64,
    /// Net change (`new_rating - old_rating`).
    pub delta: f64,
}

/// Computes standard Elo expected pairwise win probability of player A over B.
///
/// # Arguments
/// * `rating_a` - First player's rating.
/// * `rating_b` - Opponent's rating.
///
/// # Returns
/// Expected win probability in `(0.0, 1.0)`.
pub fn calculate_expected_win_probability(rating_a: f64, rating_b: f64) -> f64 {
    1.0 / (1.0 + 10.0_f64.powf((rating_b - rating_a) / 400.0))
}

/// Computes post-contest Elo deltas for all ranked contest participants.
///
/// Deltas are clamped to `[-150.0, 150.0]` and final ratings floor at `0.0`.
/// Contests with fewer than two participants yield zero change for everyone.
///
/// # Arguments
/// * `participants` - Slice of participant standings and current ratings.
///
/// # Returns
/// Vector of [`RatingChange`] entries matching the input order.
pub fn calculate_ratings(participants: &[ParticipantRating]) -> Vec<RatingChange> {
    let n = participants.len();
    if n <= 1 {
        return participants
            .iter()
            .map(|p| RatingChange {
                user_id: p.user_id,
                old_rating: p.current_rating,
                new_rating: p.current_rating,
                delta: 0.0,
            })
            .collect();
    }

    let mut changes = Vec::with_capacity(n);

    for p in participants {
        let mut expected_rank = 1.0;
        for other in participants {
            if other.user_id != p.user_id {
                expected_rank += calculate_expected_win_probability(other.current_rating, p.current_rating);
            }
        }

        let actual_rank = p.rank as f64;
        let diff = (expected_rank - actual_rank) * 16.0;
        let delta = diff.clamp(-150.0, 150.0);
        let new_rating = (p.current_rating + delta).round().max(0.0);

        changes.push(RatingChange {
            user_id: p.user_id,
            old_rating: p.current_rating,
            new_rating,
            delta: new_rating - p.current_rating,
        });
    }

    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_elo_calculation() {
        let participants = vec![
            ParticipantRating {
                user_id: 1,
                current_rating: 1500.0,
                current_volatility: 100.0,
                rank: 1,
            },
            ParticipantRating {
                user_id: 2,
                current_rating: 1500.0,
                current_volatility: 100.0,
                rank: 2,
            },
        ];
        let changes = calculate_ratings(&participants);
        assert_eq!(changes.len(), 2);
        assert!(changes[0].delta > 0.0);
        assert!(changes[1].delta < 0.0);
    }
}
