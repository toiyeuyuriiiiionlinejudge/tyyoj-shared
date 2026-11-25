use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Read, Write};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum BridgeError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON decode error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Packet exceeds maximum length: {0}")]
    PacketTooLarge(u32),
}

pub const MAX_PACKET_SIZE: u32 = 64 * 1024 * 1024; // 64 MB

/// Encodes a serializable payload into the TCP Bridge wire format:
/// `!I` (4-byte big-endian unsigned length) followed by zlib-compressed JSON payload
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

/// Decodes a packet payload given the raw decompressed or compressed stream
pub fn decode_packet<T: for<'de> Deserialize<'de>>(raw_bytes: &[u8]) -> Result<T, BridgeError> {
    let mut decoder = ZlibDecoder::new(raw_bytes);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)?;
    let value = serde_json::from_slice(&decompressed)?;
    Ok(value)
}

/// Helper to read a complete packet from an async or sync cursor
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCaseJob {
    pub id: i32,
    #[serde(default)]
    pub input_data: String,
    #[serde(default)]
    pub output_data: String,
    pub points: f64,
    #[serde(default = "default_normal")]
    pub case_type: String,
    #[serde(default)]
    pub input_file: String,
    #[serde(default)]
    pub output_file: String,
    #[serde(default)]
    pub batch_number: i32,
    #[serde(default)]
    pub batch_points: f64,
    #[serde(default)]
    pub is_pretest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionJob {
    pub submission_id: i32,
    pub problem_code: String,
    pub language: String,
    pub source_code: String,
    pub time_limit_ms: u64,
    pub memory_limit_kb: u64,
    pub testcases: Vec<TestCaseJob>,
    #[serde(default = "default_standard")]
    pub grader: String,
    #[serde(default = "default_standard")]
    pub io_method: String,
    #[serde(default)]
    pub io_input_file: String,
    #[serde(default)]
    pub io_output_file: String,
    #[serde(default = "default_standard")]
    pub checker: String,
    #[serde(default)]
    pub checker_args: String,
    #[serde(default)]
    pub custom_checker_file: String,
    #[serde(default)]
    pub output_limit_length: Option<u64>,
    #[serde(default)]
    pub short_circuit: bool,
    #[serde(default = "default_true")]
    pub partial_points: bool,
    #[serde(default)]
    pub use_problem_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCaseResult {
    pub testcase_id: i32,
    pub verdict: String,
    pub points: f64,
    pub time_taken_ms: u64,
    pub memory_taken_kb: u64,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionResult {
    pub submission_id: i32,
    pub verdict: String,
    pub points: f64,
    pub time_taken_ms: u64,
    pub memory_taken_kb: u64,
    pub testcases: Vec<TestCaseResult>,
    pub compile_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BridgeMessage {
    #[serde(rename = "handshake")]
    Handshake { name: String, key: String, problems: Vec<String> },
    #[serde(rename = "handshake_response")]
    HandshakeResponse { status: String, message: String },
    #[serde(rename = "dispatch_job")]
    DispatchJob(SubmissionJob),
    #[serde(rename = "job_result")]
    JobResult(SubmissionResult),
    #[serde(rename = "problem_updated")]
    ProblemUpdated { problem_code: String },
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
}
