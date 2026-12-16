//! Canonical judging and submission lifecycle verdicts used across the API,
//! TCP bridge, judge daemon, and UI.

use serde::{Deserialize, Serialize};
use std::fmt;

/// The 15 canonical submission and testcase verdicts supported by TYYOJ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Verdict {
    /// Accepted.
    AC,
    /// Partially Accepted (partial credit awarded via `testlib.h` `quitp` or subtasks).
    PA,
    /// Wrong Answer.
    WA,
    /// Time Limit Exceeded.
    TLE,
    /// Memory Limit Exceeded.
    MLE,
    /// Output Limit Exceeded.
    OLE,
    /// Invalid Return (non-zero exit or bad checker status).
    IR,
    /// Runtime Error (signal termination).
    RTE,
    /// Compile Error.
    CE,
    /// Internal Judge Error.
    IE,
    /// Short-Circuited (skipped after an earlier batch or fail-fast failure).
    SC,
    /// Aborted by an administrator or cancellation request.
    AB,
    /// Queued awaiting an available judge worker.
    QU,
    /// Pending initial dispatch.
    P,
    /// Default / In Progress grading state.
    D,
}

impl Verdict {
    /// Returns the short canonical uppercase code (e.g., `"AC"`, `"TLE"`).
    pub fn code(&self) -> &'static str {
        match self {
            Verdict::AC => "AC",
            Verdict::PA => "PA",
            Verdict::WA => "WA",
            Verdict::TLE => "TLE",
            Verdict::MLE => "MLE",
            Verdict::OLE => "OLE",
            Verdict::IR => "IR",
            Verdict::RTE => "RTE",
            Verdict::CE => "CE",
            Verdict::IE => "IE",
            Verdict::SC => "SC",
            Verdict::AB => "AB",
            Verdict::QU => "QU",
            Verdict::P => "P",
            Verdict::D => "D",
        }
    }

    /// Returns the human-readable English display label for this verdict.
    pub fn display_name(&self) -> &'static str {
        match self {
            Verdict::AC => "Accepted",
            Verdict::PA => "Partially Accepted",
            Verdict::WA => "Wrong Answer",
            Verdict::TLE => "Time Limit Exceeded",
            Verdict::MLE => "Memory Limit Exceeded",
            Verdict::OLE => "Output Limit Exceeded",
            Verdict::IR => "Invalid Return",
            Verdict::RTE => "Runtime Error",
            Verdict::CE => "Compile Error",
            Verdict::IE => "Internal Error",
            Verdict::SC => "Short-Circuited",
            Verdict::AB => "Aborted",
            Verdict::QU => "Queued",
            Verdict::P => "Pending",
            Verdict::D => "Judging",
        }
    }

    /// Returns `true` when judging has completed and no further transitions
    /// will occur (`QU`, `P`, and `D` return `false`).
    pub fn is_final(&self) -> bool {
        !matches!(self, Verdict::QU | Verdict::P | Verdict::D)
    }

    /// Returns `true` only when the verdict is [`Verdict::AC`].
    pub fn is_accepted(&self) -> bool {
        matches!(self, Verdict::AC)
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_verdicts_count_and_display() {
        let all = [
            Verdict::AC,
            Verdict::PA,
            Verdict::WA,
            Verdict::TLE,
            Verdict::MLE,
            Verdict::OLE,
            Verdict::IR,
            Verdict::RTE,
            Verdict::CE,
            Verdict::IE,
            Verdict::SC,
            Verdict::AB,
            Verdict::QU,
            Verdict::P,
            Verdict::D,
        ];
        assert_eq!(all.len(), 15);
        assert!(Verdict::AC.is_accepted());
        assert!(!Verdict::PA.is_accepted());
        assert!(Verdict::PA.is_final());
        assert!(!Verdict::WA.is_accepted());
        assert!(Verdict::AC.is_final());
        assert!(!Verdict::QU.is_final());
    }
}
