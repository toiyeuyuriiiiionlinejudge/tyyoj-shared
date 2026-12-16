//! Shared domain models, TCP bridge framing, problem manifest types, rating
//! calculations, contest scoring rules, and SSRF/path safety helpers for TYYOJ.

pub mod bridge;
pub mod chat;
pub mod difficulty;
pub mod identity;
pub mod media;
pub mod problem_manifest;
pub mod pvp;
pub mod rating;
pub mod safety;
pub mod scoring;
pub mod verdict;

pub use bridge::*;
pub use chat::*;
pub use difficulty::*;
pub use identity::*;
pub use media::*;
pub use problem_manifest::*;
pub use pvp::*;
pub use rating::*;
pub use safety::*;
pub use scoring::*;
pub use verdict::*;

/// Bundled Codeforces `testlib.h` header used by custom C++ checkers without network access.
pub const BUNDLED_TESTLIB_H: &str = include_str!("../assets/testlib.h");
