use serde::{Deserialize, Serialize};

/// 6 Canonical Contest Scoring Formats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContestFormat {
    TYYOJ,
    ICPC,
    IOI,
    LegacyIOI,
    AtCoder,
    ECOO,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemAttempt {
    pub problem_id: String,
    pub points: f64,
    pub max_points: f64,
    pub solved: bool,
    pub submission_time_seconds: u64,
    pub failed_attempts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContestScore {
    pub total_points: f64,
    pub penalty_seconds: u64,
    pub solved_count: u32,
}

impl ContestFormat {
    pub fn calculate_score(&self, attempts: &[ProblemAttempt]) -> ContestScore {
        match self {
            ContestFormat::ICPC => {
                let mut solved = 0;
                let mut penalty = 0;
                for a in attempts {
                    if a.solved {
                        solved += 1;
                        // 20 minutes (1200 seconds) penalty per wrong attempt
                        penalty += a.submission_time_seconds + (a.failed_attempts as u64 * 1200);
                    }
                }
                ContestScore {
                    total_points: solved as f64,
                    penalty_seconds: penalty,
                    solved_count: solved,
                }
            }
            ContestFormat::IOI | ContestFormat::LegacyIOI => {
                let mut total = 0.0;
                let mut solved = 0;
                let mut max_time = 0;
                for a in attempts {
                    total += a.points;
                    if a.solved {
                        solved += 1;
                    }
                    if a.submission_time_seconds > max_time {
                        max_time = a.submission_time_seconds;
                    }
                }
                ContestScore {
                    total_points: total,
                    penalty_seconds: max_time,
                    solved_count: solved,
                }
            }
            ContestFormat::AtCoder => {
                let mut total = 0.0;
                let mut solved = 0;
                let mut penalty = 0;
                for a in attempts {
                    if a.solved {
                        total += a.points;
                        solved += 1;
                        // 5 minutes (300 seconds) penalty per wrong submission on solved problems
                        penalty += a.submission_time_seconds + (a.failed_attempts as u64 * 300);
                    }
                }
                ContestScore {
                    total_points: total,
                    penalty_seconds: penalty,
                    solved_count: solved,
                }
            }
            ContestFormat::ECOO => {
                let mut total = 0.0;
                let mut solved = 0;
                for a in attempts {
                    if a.solved {
                        // Linear score degradation over time
                        let decay = (a.submission_time_seconds as f64 * 0.05).min(a.points * 0.4);
                        total += (a.points - decay).max(0.0);
                        solved += 1;
                    }
                }
                ContestScore {
                    total_points: total,
                    penalty_seconds: 0,
                    solved_count: solved,
                }
            }
            ContestFormat::TYYOJ => {
                let mut total = 0.0;
                let mut solved = 0;
                let mut penalty = 0;
                for a in attempts {
                    total += a.points;
                    if a.solved {
                        solved += 1;
                        penalty += a.submission_time_seconds + (a.failed_attempts as u64 * 600);
                    }
                }
                ContestScore {
                    total_points: total,
                    penalty_seconds: penalty,
                    solved_count: solved,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icpc_scoring() {
        let attempts = vec![
            ProblemAttempt {
                problem_id: "A".into(),
                points: 1.0,
                max_points: 1.0,
                solved: true,
                submission_time_seconds: 1800,
                failed_attempts: 2,
            },
            ProblemAttempt {
                problem_id: "B".into(),
                points: 0.0,
                max_points: 1.0,
                solved: false,
                submission_time_seconds: 3600,
                failed_attempts: 3,
            },
        ];
        let score = ContestFormat::ICPC.calculate_score(&attempts);
        assert_eq!(score.solved_count, 1);
        assert_eq!(score.total_points, 1.0);
        // 1800 + 2 * 1200 = 4200
        assert_eq!(score.penalty_seconds, 4200);
    }
}
