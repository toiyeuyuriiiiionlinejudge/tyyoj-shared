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
