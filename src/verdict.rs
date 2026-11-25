use serde::{Deserialize, Serialize};
use std::fmt;

/// The 14 canonical submission and testcase verdicts supported by TYYOJ
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Verdict {
    /// Accepted
    AC,
    /// Wrong Answer
    WA,
    /// Time Limit Exceeded
    TLE,
    /// Memory Limit Exceeded
    MLE,
    /// Output Limit Exceeded
    OLE,
    /// Invalid Return
    IR,
    /// Runtime Error
    RTE,
    /// Compile Error
    CE,
    /// Internal Error
    IE,
    /// Short-Circuited
    SC,
    /// Aborted
    AB,
    /// Queued
    QU,
    /// Pending
    P,
    /// Default / In Progress
    D,
}

impl Verdict {
    pub fn code(&self) -> &'static str {
        match self {
            Verdict::AC => "AC",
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

    pub fn display_name(&self) -> &'static str {
        match self {
            Verdict::AC => "Accepted",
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

    pub fn is_final(&self) -> bool {
        !matches!(self, Verdict::QU | Verdict::P | Verdict::D)
    }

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
        assert_eq!(all.len(), 14);
        assert!(Verdict::AC.is_accepted());
        assert!(!Verdict::WA.is_accepted());
        assert!(Verdict::AC.is_final());
        assert!(!Verdict::QU.is_final());
    }
}
