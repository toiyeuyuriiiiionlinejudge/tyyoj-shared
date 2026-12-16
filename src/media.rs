//! Shared Verified User storage quota constants, magic-byte image detection,
//! and SMTP verification status helpers.

use serde::{Deserialize, Serialize};

/// Default storage quota granted to Verified Users (50 MiB across Vault & Chat uploads).
pub const VERIFIED_STORAGE_QUOTA_BYTES: i64 = 52_428_800;

/// Maximum raw upload payload size accepted before lossless WebP transcoding (20 MiB).
pub const MAX_RAW_MEDIA_UPLOAD_BYTES: usize = 20 * 1024 * 1024;

/// Placeholder verification status until SMTP delivery is implemented.
pub const SMTP_VERIFICATION_STATUS_IN_DEVELOPMENT: &str = "in_development";

/// Upload origin context stored with every media record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaSourceContext {
    Admin,
    PublicVault,
    Chat,
}

impl MediaSourceContext {
    /// Returns the canonical database identifier string for this upload context.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::PublicVault => "public_vault",
            Self::Chat => "chat",
        }
    }

    /// Parses a media source context string case-insensitively.
    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "admin" => Some(Self::Admin),
            "public_vault" | "vault" => Some(Self::PublicVault),
            "chat" => Some(Self::Chat),
            _ => None,
        }
    }
}

/// Resolves a user's authoritative storage quota in bytes (`None` means unlimited).
///
/// Precedence:
/// 1. Global owner/super-admin/superuser always have unlimited (`None`).
/// 2. Explicit per-user override (`storage_quota_override` or legacy `media_quota_override`) applies next.
/// 3. Staff / content admin / curator roles have unlimited (`None`) when no override is set.
/// 4. Verified regular users receive `verified_quota_bytes` (default `52_428_800` = 50 MiB).
/// 5. Unverified regular users receive `Some(0)` and are blocked from personal/chat uploads.
pub fn resolve_effective_storage_quota_bytes(
    admin_tier: &str,
    is_staff: bool,
    is_superuser: bool,
    is_verified: bool,
    storage_quota_override: Option<i64>,
    legacy_media_quota_override: Option<i64>,
    verified_quota_bytes: i64,
) -> Option<i64> {
    if is_superuser || admin_tier == "owner" || admin_tier == "super_admin" {
        return None;
    }
    if let Some(explicit) = storage_quota_override.or(legacy_media_quota_override) {
        return Some(explicit.max(0));
    }
    if is_staff || matches!(admin_tier, "content_admin" | "curator") {
        return None;
    }
    if is_verified {
        Some(verified_quota_bytes.max(0))
    } else {
        Some(0)
    }
}

/// Detects accepted raster image formats strictly from leading magic bytes.
///
/// Accepted formats: PNG, JPEG, WebP, GIF, and BMP. Returns `None` for non-raster
/// or unrecognized byte sequences.
pub fn detect_raster_image_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if bytes.len() >= 3 && bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        return Some("jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if bytes.len() >= 26 && &bytes[0..2] == b"BM" {
        return Some("bmp");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_resolution_follows_role_precedence() {
        assert_eq!(
            resolve_effective_storage_quota_bytes(
                "owner",
                true,
                true,
                false,
                None,
                Some(100),
                VERIFIED_STORAGE_QUOTA_BYTES
            ),
            None
        );
        assert_eq!(
            resolve_effective_storage_quota_bytes(
                "none",
                false,
                false,
                false,
                None,
                None,
                VERIFIED_STORAGE_QUOTA_BYTES
            ),
            Some(0)
        );
        assert_eq!(
            resolve_effective_storage_quota_bytes(
                "none",
                false,
                false,
                true,
                None,
                None,
                VERIFIED_STORAGE_QUOTA_BYTES
            ),
            Some(52_428_800)
        );
        assert_eq!(
            resolve_effective_storage_quota_bytes(
                "none",
                false,
                false,
                true,
                Some(10_000),
                None,
                VERIFIED_STORAGE_QUOTA_BYTES
            ),
            Some(10_000)
        );
        assert_eq!(
            resolve_effective_storage_quota_bytes(
                "curator",
                false,
                false,
                false,
                None,
                Some(1024),
                VERIFIED_STORAGE_QUOTA_BYTES
            ),
            Some(1024)
        );
        assert_eq!(
            resolve_effective_storage_quota_bytes(
                "content_admin",
                true,
                false,
                false,
                None,
                None,
                VERIFIED_STORAGE_QUOTA_BYTES
            ),
            None
        );
    }

    #[test]
    fn magic_byte_sniffer_detects_supported_images_only() {
        assert_eq!(
            detect_raster_image_format(b"\x89PNG\r\n\x1a\nxxxx"),
            Some("png")
        );
        assert_eq!(
            detect_raster_image_format(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("jpeg")
        );
        assert_eq!(
            detect_raster_image_format(b"RIFF\x00\x00\x00\x00WEBP"),
            Some("webp")
        );
        assert_eq!(detect_raster_image_format(b"GIF89a...."), Some("gif"));
        let mut bmp = vec![0u8; 26];
        bmp[0..2].copy_from_slice(b"BM");
        assert_eq!(detect_raster_image_format(&bmp), Some("bmp"));
        assert_eq!(detect_raster_image_format(b"<svg></svg>"), None);
        assert_eq!(detect_raster_image_format(b"%PDF-1.7"), None);
    }
}
