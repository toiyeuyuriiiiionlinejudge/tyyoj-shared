//! Problem `init.yml` manifest schema for test cases, graders, checkers,
//! file I/O settings, and archive metadata.

use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_standard() -> String {
    "standard".to_string()
}

/// Default per-case standard output capture limit (20 MiB).
pub const DEFAULT_OUTPUT_LIMIT_BYTES: u64 = 20 * 1024 * 1024;

/// Single test case entry nested inside a batched `init.yml` group.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitBatchSubcase {
    /// Relative input filename.
    #[serde(rename = "in")]
    pub input: String,
    /// Relative expected output filename.
    pub out: String,
    /// Whether this subcase is part of contest pretests.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_pretest: bool,
}

/// Untyped test entry in `init.yml`, supporting standalone or all-or-nothing
/// batched groups.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InitTestCaseEntry {
    /// Standalone single test case with explicit point value.
    Single {
        /// Relative input filename.
        #[serde(rename = "in")]
        input: String,
        /// Relative expected output filename.
        out: String,
        /// Points awarded if this case passes.
        points: f64,
        /// Whether this case runs during contest pretests.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_pretest: bool,
    },
    /// Group of subcases evaluated together for a single combined batch score.
    Batched {
        /// Constituent subcases inside the batch.
        batched: Vec<InitBatchSubcase>,
        /// Points awarded only if every subcase in the batch passes.
        points: f64,
        /// Optional explicit batch ordinal used when preserving archive order.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        batch_number: Option<i32>,
        /// Whether this batch runs during contest pretests.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_pretest: bool,
        /// Optional explicit batch short-circuit override (disabled by default).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        short_circuit: bool,
    },
}

/// Serializable `init.yml` problem test-data manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemInitManifest {
    /// Filename of the uploaded archive if test data originated from a ZIP.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub archive: String,
    /// Grader type identifier (`standard`, `interactive`, etc.).
    #[serde(default = "default_standard")]
    pub grader: String,
    /// I/O mode (`standard` or `file`).
    #[serde(default = "default_standard")]
    pub io_method: String,
    /// Input filename used when `io_method == "file"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub io_input_file: String,
    /// Output filename used when `io_method == "file"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub io_output_file: String,
    /// Checker strategy (`standard`, `floats`, `bridged`, `themis`, etc.).
    #[serde(default = "default_standard")]
    pub checker: String,
    /// Optional checker arguments or tolerance flags.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub checker_args: String,
    /// Relative path to a custom checker source file inside the problem dir.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub custom_checker_file: String,
    /// Per-case stdout byte ceiling overriding [`DEFAULT_OUTPUT_LIMIT_BYTES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_limit_length: Option<i64>,
    /// Halt grading after the first failing test case or batch.
    #[serde(default)]
    pub short_circuit: bool,
    /// Award points proportionally across passing unbatched/batched tests.
    #[serde(default = "default_true")]
    pub partial_points: bool,
    /// Ordered test cases and batches declared in the manifest.
    #[serde(default)]
    pub test_cases: Vec<InitTestCaseEntry>,
}

impl Default for ProblemInitManifest {
    fn default() -> Self {
        Self {
            archive: String::new(),
            grader: "standard".to_string(),
            io_method: "standard".to_string(),
            io_input_file: String::new(),
            io_output_file: String::new(),
            checker: "standard".to_string(),
            checker_args: String::new(),
            custom_checker_file: String::new(),
            output_limit_length: None,
            short_circuit: false,
            partial_points: true,
            test_cases: Vec::new(),
        }
    }
}

impl ProblemInitManifest {
    /// Serializes this manifest to YAML text suitable for writing to `init.yml`.
    ///
    /// # Returns
    /// YAML-formatted string representation of [`ProblemInitManifest`].
    ///
    /// # Errors
    /// Returns [`serde_yml::Error`] if YAML serialization fails.
    pub fn to_yaml(&self) -> Result<String, serde_yml::Error> {
        serde_yml::to_string(self)
    }

    /// Parses a [`ProblemInitManifest`] from raw `init.yml` YAML content.
    ///
    /// # Arguments
    /// * `yaml` - UTF-8 YAML source text.
    ///
    /// # Returns
    /// Deserialized [`ProblemInitManifest`].
    ///
    /// # Errors
    /// Returns [`serde_yml::Error`] on invalid YAML syntax or mismatched types.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yml::Error> {
        serde_yml::from_str(yaml)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_yaml_roundtrip() {
        let m = ProblemInitManifest {
            archive: "trappingrain.zip".into(),
            grader: "standard".into(),
            io_method: "file".into(),
            io_input_file: "trappingrain.INP".into(),
            io_output_file: "trappingrain.OUT".into(),
            checker: "standard".into(),
            output_limit_length: Some(1048576),
            test_cases: vec![
                InitTestCaseEntry::Single {
                    input: "TEST01/trappingrain.INP".into(),
                    out: "TEST01/trappingrain.OUT".into(),
                    points: 10.0,
                    is_pretest: true,
                },
                InitTestCaseEntry::Batched {
                    batched: vec![InitBatchSubcase {
                        input: "TEST02/trappingrain.INP".into(),
                        out: "TEST02/trappingrain.OUT".into(),
                        is_pretest: false,
                    }],
                    points: 40.0,
                    batch_number: Some(1),
                    is_pretest: false,
                    short_circuit: false,
                },
            ],
            ..Default::default()
        };

        let y = m.to_yaml().expect("serialize yaml");
        let parsed = ProblemInitManifest::from_yaml(&y).expect("parse yaml");
        assert_eq!(parsed.io_method, "file");
        assert_eq!(parsed.test_cases.len(), 2);
    }
}
