use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_standard() -> String {
    "standard".to_string()
}

pub const DEFAULT_OUTPUT_LIMIT_BYTES: u64 = 20 * 1024 * 1024; // 20 MB

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitBatchSubcase {
    #[serde(rename = "in")]
    pub input: String,
    pub out: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_pretest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InitTestCaseEntry {
    Single {
        #[serde(rename = "in")]
        input: String,
        out: String,
        points: f64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_pretest: bool,
    },
    Batched {
        batched: Vec<InitBatchSubcase>,
        points: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        batch_number: Option<i32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_pretest: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemInitManifest {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub archive: String,
    #[serde(default = "default_standard")]
    pub grader: String,
    #[serde(default = "default_standard")]
    pub io_method: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub io_input_file: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub io_output_file: String,
    #[serde(default = "default_standard")]
    pub checker: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub checker_args: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub custom_checker_file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_limit_length: Option<i64>,
    #[serde(default)]
    pub short_circuit: bool,
    #[serde(default = "default_true")]
    pub partial_points: bool,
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
    pub fn to_yaml(&self) -> Result<String, serde_yml::Error> {
        serde_yml::to_string(self)
    }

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
