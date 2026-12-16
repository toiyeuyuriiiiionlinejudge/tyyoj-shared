//! Canonical immutable 64-character lowercase hexadecimal entity identifiers (`Hex64Id`)
//! and type-safe entity wrappers (`ProblemId`, `UserId64`, `ContestId64`, `OrgId64`, `GroupId64`).

use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::fmt;
use std::ops::Deref;

use crate::ProblemUid;

/// Returns `true` iff `value` is strictly 64 lowercase hexadecimal characters (`^[0-9a-f]{64}$`).
pub fn is_valid_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Canonical 64-character lowercase hexadecimal identifier (`^[0-9a-f]{64}$`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hex64Id(String);

impl Hex64Id {
    /// Returns the underlying 64-character lowercase hex slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Parses `raw` into [`Hex64Id`] when valid, or returns `None`.
    pub fn parse(raw: &str) -> Option<Self> {
        Self::try_from(raw).ok()
    }
}

impl TryFrom<String> for Hex64Id {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if is_valid_hex64(&value) {
            Ok(Self(value))
        } else {
            Err("invalid 64-char lowercase hex identifier")
        }
    }
}

impl TryFrom<&str> for Hex64Id {
    type Error = &'static str;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from(value.to_owned())
    }
}

impl From<Hex64Id> for String {
    fn from(value: Hex64Id) -> Self {
        value.0
    }
}

impl AsRef<str> for Hex64Id {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Hex64Id {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl Deref for Hex64Id {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for Hex64Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Backward-compatible alias for immutable problem identifiers (`problems.uid` / `problemid`).
pub type ProblemId = ProblemUid;

macro_rules! define_entity_hex64_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(Hex64Id);

        impl $name {
            /// Returns the underlying 64-character lowercase hex slice.
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }

            /// Returns a borrowed reference to the underlying [`Hex64Id`].
            pub fn as_hex64(&self) -> &Hex64Id {
                &self.0
            }

            /// Parses `raw` into this typed identifier when valid, or returns `None`.
            pub fn parse(raw: &str) -> Option<Self> {
                Self::try_from(raw).ok()
            }
        }

        impl TryFrom<String> for $name {
            type Error = &'static str;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Hex64Id::try_from(value).map(Self)
            }
        }

        impl TryFrom<&str> for $name {
            type Error = &'static str;

            fn try_from(value: &str) -> Result<Self, Self::Error> {
                Hex64Id::try_from(value).map(Self)
            }
        }

        impl From<Hex64Id> for $name {
            fn from(value: Hex64Id) -> Self {
                Self(value)
            }
        }

        impl From<$name> for Hex64Id {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0.into()
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.0.as_str()
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                self.0.as_str()
            }
        }

        impl Deref for $name {
            type Target = str;

            fn deref(&self) -> &Self::Target {
                self.0.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

define_entity_hex64_id!(
    /// Immutable 64-char hex user identifier (`users.userid`).
    UserId64
);
define_entity_hex64_id!(
    /// Immutable 64-char hex contest identifier (`contests.contestid`).
    ContestId64
);
define_entity_hex64_id!(
    /// Immutable 64-char hex organization identifier (`organizations.orgid`).
    OrgId64
);
define_entity_hex64_id!(
    /// Immutable 64-char hex problem group identifier (`problem_groups.groupid`).
    GroupId64
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_strict_lowercase_hex64() {
        let valid = "0123456789abcdef".repeat(4);
        assert!(is_valid_hex64(&valid));
        let id = Hex64Id::try_from(valid.clone()).expect("valid hex64");
        assert_eq!(id.as_str(), valid);
        assert_eq!(Hex64Id::parse(&valid), Some(id.clone()));

        for invalid in [
            "",
            &"a".repeat(63),
            &"a".repeat(65),
            &"A".repeat(64),
            &format!("{}g", "a".repeat(63)),
            &format!("{} ", "a".repeat(63)),
            "../etc/passwd",
            &format!("../{}", "a".repeat(61)),
        ] {
            assert!(!is_valid_hex64(invalid), "should reject {invalid:?}");
            assert!(Hex64Id::try_from(invalid).is_err());
            assert!(serde_json::from_value::<Hex64Id>(serde_json::json!(invalid)).is_err());
            assert!(serde_json::from_value::<UserId64>(serde_json::json!(invalid)).is_err());
            assert!(serde_json::from_value::<ContestId64>(serde_json::json!(invalid)).is_err());
            assert!(serde_json::from_value::<OrgId64>(serde_json::json!(invalid)).is_err());
            assert!(serde_json::from_value::<GroupId64>(serde_json::json!(invalid)).is_err());
        }
    }

    #[test]
    fn entity_wrappers_roundtrip_and_interoperate() {
        let raw = "fe".repeat(32);
        let hex = Hex64Id::try_from(raw.as_str()).unwrap();
        let uid = UserId64::from(hex.clone());
        let cid = ContestId64::try_from(raw.as_str()).unwrap();
        let oid = OrgId64::try_from(raw.as_str()).unwrap();
        let gid = GroupId64::try_from(raw.as_str()).unwrap();
        let pid: ProblemId = ProblemUid::from(hex.clone());

        assert_eq!(uid.as_str(), raw);
        assert_eq!(cid.as_str(), raw);
        assert_eq!(oid.as_str(), raw);
        assert_eq!(gid.as_str(), raw);
        assert_eq!(pid.as_str(), raw);
        assert_eq!(Hex64Id::from(pid), hex);

        let json = serde_json::to_string(&uid).unwrap();
        assert_eq!(json, format!("\"{raw}\""));
        let decoded: UserId64 = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, uid);
    }
}
