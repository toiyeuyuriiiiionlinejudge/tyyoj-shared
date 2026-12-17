//! Binary-framed zlib/JSON wire protocol shared between `tyyoj-backend` and
//! `tyyoj-judge` daemons over the TCP judge bridge.

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Read, Write};
use thiserror::Error;

/// Errors raised when encoding, decoding, or framing bridge packets.
#[derive(Error, Debug)]
pub enum BridgeError {
    /// Underlying stream or compression I/O failure.
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    /// Malformed JSON payload inside a bridge frame.
    #[error("JSON decode error: {0}")]
    Json(#[from] serde_json::Error),
    /// Declared payload length exceeds [`MAX_PACKET_SIZE`].
    #[error("Packet exceeds maximum length: {0}")]
    PacketTooLarge(u32),
}

/// Hard cap on a single compressed bridge frame payload (64 MiB).
pub const MAX_PACKET_SIZE: u32 = 64 * 1024 * 1024;

/// Encodes a serializable message into a bridge wire packet (`!I` length
/// prefix followed by zlib-compressed JSON).
///
/// # Arguments
/// * `value` - Serializable payload to frame and compress.
///
/// # Returns
/// Framed packet bytes ready to write to a TCP stream.
///
/// # Errors
/// Returns [`BridgeError`] if JSON serialization or zlib compression fails.
pub fn encode_packet<T: Serialize>(value: &T) -> Result<Vec<u8>, BridgeError> {
    let json_bytes = serde_json::to_vec(value)?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&json_bytes)?;
    let compressed = encoder.finish()?;

    let mut packet = Vec::with_capacity(4 + compressed.len());
    packet.write_u32::<BigEndian>(compressed.len() as u32)?;
    packet.extend_from_slice(&compressed);

    Ok(packet)
}

/// Decompresses a zlib-encoded frame body and deserializes it from JSON.
///
/// # Arguments
/// * `raw_bytes` - Compressed payload bytes stripped of the 4-byte length header.
///
/// # Returns
/// Deserialized message of type `T`.
///
/// # Errors
/// Returns [`BridgeError`] on corrupt zlib streams or unexpected JSON schemas.
pub fn decode_packet<T: for<'de> Deserialize<'de>>(raw_bytes: &[u8]) -> Result<T, BridgeError> {
    let mut decoder = ZlibDecoder::new(raw_bytes);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)?;
    let value = serde_json::from_slice(&decompressed)?;
    Ok(value)
}

/// Attempts to carve one complete length-prefixed frame out of a stream buffer.
///
/// # Arguments
/// * `buffer` - Accumulated TCP read buffer starting on a frame boundary.
///
/// # Returns
/// `Ok(Some((bytes_consumed, compressed_payload)))` when a full frame is
/// available, or `Ok(None)` when more bytes are needed from the socket.
///
/// # Errors
/// Returns [`BridgeError::PacketTooLarge`] if the declared frame length exceeds
/// [`MAX_PACKET_SIZE`].
pub fn read_packet_from_slice(buffer: &[u8]) -> Result<Option<(usize, Vec<u8>)>, BridgeError> {
    if buffer.len() < 4 {
        return Ok(None);
    }
    let mut cursor = Cursor::new(&buffer[..4]);
    let length = cursor.read_u32::<BigEndian>()?;
    if length > MAX_PACKET_SIZE {
        return Err(BridgeError::PacketTooLarge(length));
    }
    let total_needed = 4 + length as usize;
    if buffer.len() < total_needed {
        return Ok(None);
    }
    let payload = buffer[4..total_needed].to_vec();
    Ok(Some((total_needed, payload)))
}

fn default_normal() -> String {
    "normal".to_string()
}

fn default_standard() -> String {
    "standard".to_string()
}

fn default_true() -> bool {
    true
}

fn default_full_phase() -> String {
    "full".to_string()
}

/// Single test case definition delivered inside a [`SubmissionJob`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCaseJob {
    /// Database identifier for the test case row.
    pub id: i32,
    /// Inline input payload when test data is embedded rather than file-backed.
    #[serde(default)]
    pub input_data: String,
    /// Inline expected output payload when embedded rather than file-backed.
    #[serde(default)]
    pub output_data: String,
    /// Point weight awarded when this case (or its enclosing batch) passes.
    pub points: f64,
    /// Classification string (`"normal"`, `"pretest"`, etc.).
    #[serde(default = "default_normal")]
    pub case_type: String,
    /// Relative input file path inside the problem directory on disk.
    #[serde(default)]
    pub input_file: String,
    /// Relative output file path inside the problem directory on disk.
    #[serde(default)]
    pub output_file: String,
    /// Batch identifier (`0` for unbatched independent cases).
    #[serde(default)]
    pub batch_number: i32,
    /// Total points awarded when every case in `batch_number` passes.
    #[serde(default)]
    pub batch_points: f64,
    /// Whether this test case runs during pretest-only contest judging.
    #[serde(default)]
    pub is_pretest: bool,
    /// Optional explicit batch-level short-circuit toggle (disabled unless configured).
    #[serde(default)]
    pub batch_short_circuit: bool,
}

/// Random, immutable storage identity. Never a permission grant.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProblemUid(crate::identity::Hex64Id);

impl TryFrom<String> for ProblemUid {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        crate::identity::Hex64Id::try_from(value)
            .map(Self)
            .map_err(|_| "invalid problem UID")
    }
}

impl TryFrom<&str> for ProblemUid {
    type Error = &'static str;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from(value.to_owned())
    }
}

impl From<crate::identity::Hex64Id> for ProblemUid {
    fn from(value: crate::identity::Hex64Id) -> Self {
        Self(value)
    }
}

impl From<ProblemUid> for crate::identity::Hex64Id {
    fn from(value: ProblemUid) -> Self {
        value.0
    }
}

impl From<ProblemUid> for String {
    fn from(value: ProblemUid) -> Self {
        value.0.into()
    }
}

impl ProblemUid {
    /// Canonical lowercase hexadecimal representation.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl AsRef<str> for ProblemUid {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl std::ops::Deref for ProblemUid {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        self.0.as_str()
    }
}

impl std::fmt::Display for ProblemUid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// Full execution specification dispatched from backend to a connected judge.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionJob {
    /// Target submission primary key.
    pub submission_id: i32,
    /// Problem UID identifying the test data directory and `init.yml`.
    pub problem_uid: ProblemUid,
    /// Compiler/runtime language key (`CPP14`, `PY3`, `JAVA`, etc.).
    pub language: String,
    /// User-submitted source text.
    pub source_code: String,
    /// Per-case CPU/wall execution time limit in milliseconds.
    pub time_limit_ms: u64,
    /// Memory cap in kibibytes.
    pub memory_limit_kb: u64,
    /// Ordered test cases to evaluate.
    pub testcases: Vec<TestCaseJob>,
    /// Grader strategy identifier (`"standard"`, etc.).
    #[serde(default = "default_standard")]
    pub grader: String,
    /// I/O routing mode (`"standard"` or `"file"`).
    #[serde(default = "default_standard")]
    pub io_method: String,
    /// Input filename mounted into the sandbox when `io_method == "file"`.
    #[serde(default)]
    pub io_input_file: String,
    /// Output filename read back from the sandbox when `io_method == "file"`.
    #[serde(default)]
    pub io_output_file: String,
    /// Checker identifier (`"standard"`, `"floats"`, `"bridged"`, etc.).
    #[serde(default = "default_standard")]
    pub checker: String,
    /// Optional command-line / tolerance arguments for the checker.
    #[serde(default)]
    pub checker_args: String,
    /// Relative path to a custom C++/Python checker source file.
    #[serde(default)]
    pub custom_checker_file: String,
    /// Maximum captured stdout bytes per test case before OLE is triggered.
    #[serde(default)]
    pub output_limit_length: Option<u64>,
    /// Stop evaluating remaining cases after the first failure if `true`.
    #[serde(default)]
    pub short_circuit: bool,
    /// Preserve partial points from passing cases/batches when overall != AC.
    #[serde(default = "default_true")]
    pub partial_points: bool,
    /// Read test data files directly from the mounted problem directory.
    #[serde(default)]
    pub use_problem_dir: bool,
    /// Evaluation scope for this dispatch (`"pretest"` or `"full"`).
    #[serde(default = "default_full_phase")]
    pub grading_phase: String,
}

/// Evaluation outcome recorded for a single test case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCaseResult {
    /// Referenced test case identifier.
    pub testcase_id: i32,
    /// Canonical verdict code (`"AC"`, `"WA"`, `"TLE"`, `"MLE"`, `"SC"`, ...).
    pub verdict: String,
    /// Awarded points for this case.
    pub points: f64,
    /// Measured CPU/wall time in milliseconds.
    pub time_taken_ms: u64,
    /// Peak resident memory in kibibytes.
    pub memory_taken_kb: u64,
    /// Captured standard output (truncated as configured).
    pub stdout: String,
    /// Captured standard error or diagnostic note.
    pub stderr: String,
    /// 1-based ordinal testcase index within the problem suite.
    #[serde(default)]
    pub case_number: i32,
    /// Batch/subtask identifier (`0` for standalone cases).
    #[serde(default)]
    pub batch_id: i32,
    /// Maximum possible raw points for this standalone case (`0` for batched subcases).
    #[serde(default)]
    pub max_points: f64,
    /// Checker feedback diagnostic (truncated, up to 512 chars).
    #[serde(default)]
    pub checker_feedback: String,
    /// Truncated testcase input preview (up to 512 chars).
    #[serde(default)]
    pub input_preview: String,
    /// Truncated expected output preview (up to 512 chars).
    #[serde(default)]
    pub expected_preview: String,
    /// Truncated user output preview (up to 512 chars).
    #[serde(default)]
    pub output_preview: String,
    /// Whether this test case is marked as a contest pretest.
    #[serde(default)]
    pub is_pretest: bool,
}

/// Aggregate grading outcome returned from `tyyoj-judge` to `tyyoj-backend`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionResult {
    /// Evaluated submission primary key.
    pub submission_id: i32,
    /// Overall submission verdict code.
    pub verdict: String,
    /// Total earned points across cases and batches.
    pub points: f64,
    /// Cumulative runtime across executed cases in milliseconds.
    pub time_taken_ms: u64,
    /// Peak memory observed across all executed cases in kibibytes.
    pub memory_taken_kb: u64,
    /// Per-testcase breakdown in execution order.
    pub testcases: Vec<TestCaseResult>,
    /// Compiler stderr if compilation failed (`CE`).
    pub compile_error: Option<String>,
    /// Worker judge node name that evaluated this submission.
    #[serde(default)]
    pub judge_name: String,
    /// Evaluation scope completed (`"pretest"` or `"full"`).
    #[serde(default = "default_full_phase")]
    pub grading_phase: String,
    /// Whether all pretest testcases passed (`None` if problem defines zero pretests or unjudged).
    #[serde(default)]
    pub pretest_passed: Option<bool>,
}

/// Tagged envelope for messages exchanged over the TYYOJ TCP bridge.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BridgeMessage {
    /// Judge-initiated authentication handshake announcing supported problems.
    #[serde(rename = "handshake_v2")]
    Handshake {
        /// Unique worker identifier configured on the judge daemon.
        name: String,
        /// Shared bridge secret verified in constant time by the backend.
        key: String,
        /// Locally present problem UIDs detected in the judge data directory.
        problems: Vec<ProblemUid>,
        /// Canonical compiler/runtime language keys advertised by this judge worker.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        supported_languages: Vec<String>,
    },
    /// Backend acknowledgement or rejection for a [`BridgeMessage::Handshake`].
    #[serde(rename = "handshake_response_v2")]
    HandshakeResponse {
        /// Status tag (`"ok"` or error code).
        status: String,
        /// Human-readable handshake status note.
        message: String,
    },
    /// Backend-to-judge dispatch carrying a submission grading job.
    #[serde(rename = "dispatch_job")]
    DispatchJob(SubmissionJob),
    /// Judge-to-backend notification that compilation/grading has started.
    #[serde(rename = "grading-begin")]
    GradingBegin {
        /// Submission identifier.
        submission_id: i64,
        /// Resolved testcase count across all batches.
        #[serde(default)]
        total_cases: i32,
        /// Maximum achievable score for the problem (legacy compatibility fallback).
        #[serde(default)]
        max_points: f64,
        /// Raw sum of testcase/subtask weights evaluated by the judge.
        #[serde(default)]
        case_total: f64,
    },
    /// Judge-to-backend compiler diagnostic message emitted around compilation.
    #[serde(rename = "compile-message")]
    CompileMessage {
        /// Submission identifier.
        submission_id: i64,
        /// Compiler stderr/diagnostic excerpt.
        #[serde(default)]
        log: String,
        /// Whether compilation failed with an error (`CE`).
        #[serde(default)]
        is_error: bool,
    },
    /// Judge-to-backend incremental progress packet emitted per evaluated testcase.
    #[serde(rename = "test-case-status")]
    TestCaseStatus {
        /// Submission identifier.
        submission_id: i64,
        /// 1-based testcase ordinal completed so far.
        case_num: i32,
        /// Total testcase count resolved for the job.
        total_cases: i32,
        /// Cumulative passed (`AC`) testcase count so far.
        passed_cases: i32,
        /// Case verdict code (`AC`, `WA`, `TLE`, `MLE`, `RTE`, `OLE`, `IR`, `AB`, `IE`).
        verdict: String,
        /// Case execution runtime in milliseconds.
        time_ms: f64,
        /// Case peak memory usage in kibibytes.
        memory_kb: i64,
        /// Optional cumulative raw batch/case points awarded so far.
        #[serde(default)]
        batch_points: Option<f64>,
        /// Explicit cumulative raw testcase points earned so far.
        #[serde(default)]
        case_points: Option<f64>,
    },
    /// Judge-to-backend notification when a scoring batch finishes.
    #[serde(rename = "batch-end")]
    BatchEnd {
        /// Submission identifier.
        submission_id: i64,
        /// 1-based batch ordinal that just completed.
        batch_num: i32,
        /// Cumulative raw points awarded across completed batches so far.
        points: f64,
        /// Raw total weight across all cases/batches in this job.
        max_points: f64,
        /// Explicit raw total weight across all cases/batches in this job.
        #[serde(default)]
        case_total: f64,
        /// Batch aggregate verdict code.
        verdict: String,
    },
    /// Judge-to-backend completion summary emitted right before `job_result`.
    #[serde(rename = "grading-end")]
    GradingEnd {
        /// Submission identifier.
        submission_id: i64,
        /// Final canonical verdict code.
        verdict: String,
        /// Final raw earned testcase/batch points.
        points: f64,
        /// Raw total weight across all cases/batches in this job.
        max_points: f64,
        /// Explicit raw total weight across all cases/batches in this job.
        #[serde(default)]
        case_total: f64,
        /// Peak testcase runtime in milliseconds.
        time_ms: f64,
        /// Peak testcase memory in kibibytes.
        memory_kb: i64,
        /// Total testcase count evaluated.
        total_cases: i32,
        /// Number of testcases passed (`AC`).
        passed_cases: i32,
        /// Compiler error log if compilation failed.
        #[serde(default)]
        compile_error: String,
    },
    /// Judge-to-backend completion report carrying [`SubmissionResult`].
    #[serde(rename = "job_result")]
    JobResult(SubmissionResult),
    /// Cache invalidation hint emitted when test data or `init.yml` changes.
    #[serde(rename = "problem_updated")]
    ProblemUpdated {
        /// Problem UID whose local cache should be considered stale.
        problem_uid: ProblemUid,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Handshake {
        name: String,
        problems: Vec<String>,
    }

    #[test]
    fn test_wire_framing_roundtrip() {
        let msg = Handshake {
            name: "judge-1".into(),
            problems: vec!["aplusb".into(), "fibonacci".into()],
        };

        let packet = encode_packet(&msg).expect("encoding should succeed");
        assert!(packet.len() > 4);

        let parsed = read_packet_from_slice(&packet).expect("read packet should succeed");
        assert!(parsed.is_some());
        let (consumed, raw_compressed) = parsed.unwrap();
        assert_eq!(consumed, packet.len());

        let decoded: Handshake = decode_packet(&raw_compressed).expect("decode should succeed");
        assert_eq!(decoded, msg);
    }

    #[test]
    fn test_progress_bridge_messages_roundtrip() {
        let msgs = vec![
            BridgeMessage::GradingBegin {
                submission_id: 42,
                total_cases: 5,
                max_points: 100.0,
                case_total: 100.0,
            },
            BridgeMessage::CompileMessage {
                submission_id: 42,
                log: "warning: unused variable".into(),
                is_error: false,
            },
            BridgeMessage::TestCaseStatus {
                submission_id: 42,
                case_num: 2,
                total_cases: 5,
                passed_cases: 2,
                verdict: "AC".into(),
                time_ms: 12.5,
                memory_kb: 2048,
                batch_points: Some(40.0),
                case_points: Some(40.0),
            },
            BridgeMessage::BatchEnd {
                submission_id: 42,
                batch_num: 1,
                points: 40.0,
                max_points: 100.0,
                case_total: 100.0,
                verdict: "AC".into(),
            },
            BridgeMessage::GradingEnd {
                submission_id: 42,
                verdict: "AC".into(),
                points: 100.0,
                max_points: 100.0,
                case_total: 100.0,
                time_ms: 12.5,
                memory_kb: 2048,
                total_cases: 5,
                passed_cases: 5,
                compile_error: String::new(),
            },
        ];

        for msg in msgs {
            let packet = encode_packet(&msg).expect("encode progress message");
            let (_, payload) = read_packet_from_slice(&packet)
                .expect("read packet")
                .expect("complete packet");
            let decoded: BridgeMessage = decode_packet(&payload).expect("decode progress message");
            assert_eq!(
                serde_json::to_value(&decoded).unwrap(),
                serde_json::to_value(&msg).unwrap()
            );
        }
    }
}

#[test]
fn strict_uid_protocol() {
    for bad in [
        "a".repeat(63),
        "A".repeat(64),
        "z".repeat(64),
        "../data".into(),
    ] {
        assert!(serde_json::from_value::<ProblemUid>(serde_json::json!(bad)).is_err());
    }
    let uid = ProblemUid::try_from("ab".repeat(32)).unwrap();
    let msg = BridgeMessage::Handshake {
        name: "test".into(),
        key: "test".into(),
        problems: vec![uid],
        supported_languages: vec!["CPP14".into(), "cpp_themis".into()],
    };
    let wire = serde_json::to_string(&msg).unwrap();
    assert!(wire.contains("cpp_themis"));
    assert!(serde_json::from_str::<BridgeMessage>(&wire).is_ok());
    let legacy_wire = serde_json::json!({
        "type": "handshake_v2",
        "name": "legacy",
        "key": "secret",
        "problems": []
    })
    .to_string();
    assert!(serde_json::from_str::<BridgeMessage>(&legacy_wire).is_ok());
    assert!(
        serde_json::from_str::<BridgeMessage>(&wire.replace("handshake_v2", "handshake")).is_err()
    );
}
