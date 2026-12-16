//! Shared path sanitization, URL validation, natural ordering, and
//! constant-time comparison primitives for TYYOJ services.

use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Component, Path};
use subtle::ConstantTimeEq;
use url::{Host, Url};

/// Parsed HTTP(S) URL string alongside an optional `(host, port)` pair when the
/// authority names a DNS hostname requiring runtime IP resolution.
pub type ValidatedUrlParts = (String, Option<(String, u16)>);

/// Returns the lowercase hexadecimal SHA-256 digest of `data`.
///
/// # Arguments
/// * `data` - Arbitrary input byte slice to digest.
///
/// # Returns
/// 64-character lowercase hexadecimal SHA-256 digest string.
pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Compares two strings in constant time to prevent timing side-channel leaks.
///
/// Both inputs are digested with SHA-256 so the equality check operates on
/// fixed-length digests, paired with a constant-time byte-length comparison.
///
/// # Arguments
/// * `a` - First secret or token string to compare.
/// * `b` - Second secret or token string to compare.
///
/// # Returns
/// `true` if `a` and `b` have identical byte sequences, otherwise `false`.
pub fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ha = Sha256::digest(a.as_bytes());
    let hb = Sha256::digest(b.as_bytes());
    let digest_eq: bool = ha.as_slice().ct_eq(hb.as_slice()).into();
    let len_eq: bool = (a.len() as u64)
        .to_le_bytes()
        .ct_eq(&(b.len() as u64).to_le_bytes())
        .into();
    digest_eq && len_eq
}

/// Checks whether an IP address belongs to an internal, loopback, link-local,
/// multicast, or otherwise restricted network range for SSRF protection.
///
/// Handles IPv4, IPv6, and IPv4-mapped IPv6 addresses uniformly.
///
/// # Arguments
/// * `ip` - Parsed network address to inspect.
///
/// # Returns
/// `true` if outbound HTTP(S) connections to `ip` must be blocked.
pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_ipv4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_forbidden_ipv4(mapped);
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00 // Unique Local Address (fc00::/7)
                || (seg0 & 0xffc0) == 0xfe80 // Link-Local (fe80::/10)
        }
    }
}

fn is_forbidden_ipv4(v4: Ipv4Addr) -> bool {
    let octets = v4.octets();
    let is_cgnat = octets[0] == 100 && (64..=127).contains(&octets[1]);
    let is_benchmark = octets[0] == 198 && (octets[1] == 18 || octets[1] == 19);
    let is_this_net = octets[0] == 0;
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_multicast()
        || v4.is_broadcast()
        || v4.is_unspecified()
        || is_cgnat
        || is_benchmark
        || is_this_net
}

fn extract_raw_authority_host(raw_url: &str) -> &str {
    let after_scheme = raw_url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(raw_url);
    let authority = after_scheme
        .split(&['/', '?', '#'][..])
        .next()
        .unwrap_or("");
    if authority.starts_with('[') {
        authority
            .find(']')
            .map(|end| &authority[1..end])
            .unwrap_or(authority)
    } else {
        authority
            .rsplit_once(':')
            .map(|(h, _)| h)
            .unwrap_or(authority)
    }
}

fn is_encoded_numeric_ip_host(raw_host: &str) -> bool {
    let lower = raw_host.to_ascii_lowercase();
    lower.parse::<u64>().is_ok()
        || lower.starts_with("0x")
        || lower.split('.').all(|seg| {
            !seg.is_empty()
                && (seg.starts_with("0x")
                    || (seg.len() > 1
                        && seg.starts_with('0')
                        && seg.chars().all(|c| c.is_ascii_digit())))
        })
}

/// Validates HTTP(S) or optional safe relative URL syntax using WHATWG parsing
/// and blocks loopback, metadata, private IPv4/IPv6 literals, and control chars.
///
/// # Arguments
/// * `raw` - Untrusted URL string submitted by a user or manifest.
/// * `allow_relative_prefix` - Optional safe site-relative prefix such as `"/"`
///   to permit non-protocol-relative internal paths.
///
/// # Returns
/// Normalized trimmed URL and optional `(hostname, port)` for DNS verification.
///
/// # Errors
/// Returns a static validation message if the scheme, authority, host, port,
/// or character set violates SSRF or XSS safety constraints.
pub fn validate_safe_http_url_syntax(
    raw: &str,
    allow_relative_prefix: Option<&str>,
) -> Result<ValidatedUrlParts, &'static str> {
    if raw.chars().any(|c| c.is_control()) {
        return Err("URL contains invalid control characters.");
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok((String::new(), None));
    }

    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>'))
    {
        return Err("URL contains unsafe characters.");
    }

    if let Some(prefix) = allow_relative_prefix
        && trimmed.starts_with(prefix)
        && !trimmed.starts_with("//")
    {
        return Ok((trimmed.to_string(), None));
    }

    let parsed = Url::parse(trimmed).map_err(|_| {
        let lower = trimmed.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            "URL must use http:// or https://."
        } else {
            "URL must specify a valid host without embedded credentials."
        }
    })?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("URL must use http:// or https://.");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL must specify a valid host without embedded credentials.");
    }

    let raw_host = extract_raw_authority_host(trimmed);
    if is_encoded_numeric_ip_host(raw_host) {
        return Err("Encoded numeric or octal IP hosts are forbidden.");
    }

    match parsed.host() {
        Some(Host::Domain(domain)) => {
            let host = domain.to_ascii_lowercase();
            if host.is_empty()
                || host == "localhost"
                || host.ends_with(".localhost")
                || host.ends_with(".local")
                || host.ends_with(".internal")
                || host == "metadata"
                || host == "metadata.google.internal"
            {
                return Err(
                    "Target host is restricted (internal/loopback addresses are forbidden).",
                );
            }
            let port = parsed.port_or_known_default().unwrap_or(80);
            Ok((trimmed.to_string(), Some((host, port))))
        }
        Some(Host::Ipv4(v4)) => {
            if is_forbidden_ip(IpAddr::V4(v4)) {
                return Err("Target IP address is in a restricted internal or private range.");
            }
            Ok((trimmed.to_string(), None))
        }
        Some(Host::Ipv6(v6)) => {
            if is_forbidden_ip(IpAddr::V6(v6)) {
                return Err("Target IP address is in a restricted internal or private range.");
            }
            Ok((trimmed.to_string(), None))
        }
        None => Err("URL must specify a valid host without embedded credentials."),
    }
}

/// Validates an administrator-configured public HTTP(S) base URL prefix.
///
/// Unlike [`validate_safe_http_url_syntax`], this permits local/intranet hosts
/// (e.g., `http://localhost:8080`) for local deployments while still forbidding
/// queries, fragments, embedded credentials, and non-HTTP(S) schemes.
///
/// # Arguments
/// * `raw` - Raw base URL string supplied by configuration.
///
/// # Returns
/// Trimmed base URL without trailing slashes (or an empty string to reset).
///
/// # Errors
/// Returns a static message if the URL exceeds 512 chars or is malformed.
pub fn validate_http_base_url(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim().trim_end_matches('/').to_string();
    if trimmed.is_empty() {
        return Ok(trimmed);
    }
    if trimmed.len() > 512 {
        return Err("Media Base URL must not exceed 512 characters.");
    }
    if trimmed.chars().any(|c| {
        c.is_control() || c.is_whitespace() || matches!(c, '?' | '#' | '"' | '\'' | '<' | '>')
    }) {
        return Err("Media Base URL contains invalid characters or query strings.");
    }

    let parsed = Url::parse(&trimmed).map_err(|_| {
        let lower = trimmed.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            "Media Base URL must be empty or begin with http:// or https://."
        } else {
            "Media Base URL must specify a valid HTTP(S) host."
        }
    })?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Media Base URL must be empty or begin with http:// or https://.");
    }
    if !parsed.has_host()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("Media Base URL must specify a valid HTTP(S) host.");
    }

    Ok(trimmed)
}

/// Validates an ASCII identifier slug (problem codes, keys, short handles).
///
/// # Arguments
/// * `raw` - Raw identifier string.
/// * `max_len` - Maximum permitted character length.
///
/// # Returns
/// Trimmed validated slug containing only ASCII alphanumeric, `_`, or `-`.
///
/// # Errors
/// Returns a static validation message when empty, oversized, or containing
/// disallowed characters.
pub fn sanitize_identifier_slug(raw: &str, max_len: usize) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > max_len {
        return Err("Invalid problem code.");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("Invalid problem code characters.");
    }
    Ok(trimmed.to_string())
}

/// Validates a single local filename without directory separators or traversal.
///
/// # Arguments
/// * `raw` - Candidate filename string.
/// * `max_len` - Maximum permitted byte length.
/// * `allow_empty` - Whether an empty string is valid.
///
/// # Returns
/// Trimmed filename verified to represent at most one [`Component::Normal`].
///
/// # Errors
/// Returns a static message if the filename contains separators, traversal
/// segments, control characters, colons, or exceeds `max_len`.
pub fn sanitize_single_filename(
    raw: &str,
    max_len: usize,
    allow_empty: bool,
) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return if allow_empty {
            Ok(String::new())
        } else {
            Err("Invalid I/O filename.")
        };
    }
    if trimmed.len() > max_len
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains("..")
        || trimmed.chars().any(|c| c.is_control() || c == '\0')
    {
        return Err("Invalid I/O filename.");
    }

    let mut comps = Path::new(trimmed).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(trimmed.to_string()),
        _ => Err("Invalid I/O filename."),
    }
}

/// Validates and normalizes an archive-relative path against Zip Slip and
/// directory traversal (`..`, absolute roots, Windows drive letters, NUL).
///
/// Backslashes are normalized to `/` and redundant `.` or empty segments are
/// stripped while rejecting reserved `.archive*` / `.staging*` prefixes.
///
/// # Arguments
/// * `raw` - Untrusted relative path inside a problem archive or manifest.
///
/// # Returns
/// Forward-slash normalized relative path guaranteed to contain only normal
/// path components (or an empty string if it only named directory markers).
///
/// # Errors
/// Returns a static message on empty input, NUL bytes, leading slashes, drive
/// prefixes, traversal segments, or reserved internal directories.
pub fn sanitize_relative_path(raw: &str) -> Result<String, &'static str> {
    if raw.is_empty() || raw.contains('\0') || raw.chars().any(|c| c.is_control()) {
        return Err("Unsafe or malformed archive entry path.");
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err("Archive contains unsafe absolute entry path.");
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err("Archive contains unsafe Windows drive prefix.");
    }

    let normalized = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".."
            || seg.contains(':')
            || seg.starts_with(".archive")
            || seg.starts_with(".staging")
        {
            return Err("Archive contains directory traversal or reserved entry path.");
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        return Ok(String::new());
    }

    let joined = parts.join("/");
    for comp in Path::new(&joined).components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err("Archive contains unsafe path component.");
        }
    }
    Ok(joined)
}

/// Performs case-insensitive natural alphanumeric ordering (`TEST2` < `TEST10`).
///
/// Contiguous ASCII digit runs are compared by numeric magnitude rather than
/// lexicographical order, with case-sensitive tie-breaking at equal lengths.
///
/// # Arguments
/// * `a` - First label or path to compare.
/// * `b` - Second label or path to compare.
///
/// # Returns
/// Standard [`Ordering`] placing smaller numbers before larger numbers.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0usize, 0usize);

    while i < ab.len() && j < bb.len() {
        if ab[i].is_ascii_digit() && bb[j].is_ascii_digit() {
            let (i_start, j_start) = (i, j);
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let a_digits = &a[i_start..i];
            let b_digits = &b[j_start..j];
            let a_trim = a_digits.trim_start_matches('0');
            let b_trim = b_digits.trim_start_matches('0');
            let ord = a_trim
                .len()
                .cmp(&b_trim.len())
                .then_with(|| a_trim.cmp(b_trim));
            if ord != Ordering::Equal {
                return ord;
            }
            let len_ord = a_digits.len().cmp(&b_digits.len());
            if len_ord != Ordering::Equal {
                return len_ord;
            }
        } else {
            let ca = ab[i].to_ascii_lowercase();
            let cb = bb[j].to_ascii_lowercase();
            if ca != cb {
                return ca.cmp(&cb);
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

/// Truncates `raw` cleanly at a UTF-8 character boundary to at most `max_chars`
/// Unicode scalar values, appending `"...[truncated]"` when shortened.
pub fn truncate_utf8_preview(raw: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut chars = raw.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}...[truncated]", prefix)
    } else {
        prefix
    }
}

/// Encodes raw binary bytes as lowercase hexadecimal text.
pub fn encode_hex(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

/// Decodes hexadecimal text back into raw bytes.
///
/// # Errors
/// Returns an error description if `raw` contains invalid hex characters or an odd length.
pub fn decode_hex(raw: &str) -> Result<Vec<u8>, String> {
    hex::decode(raw.trim()).map_err(|e| format!("Invalid hex payload: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constant_time_str_eq() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(constant_time_str_eq("tyyoj-secret", "tyyoj-secret"));
        assert!(!constant_time_str_eq("tyyoj-secret", "tyyoj-secreT"));
        assert!(!constant_time_str_eq("short", "much-longer-secret"));
    }

    #[test]
    fn test_ssrf_url_validation() {
        assert!(validate_safe_http_url_syntax("https://example.com/a.png", None).is_ok());
        assert!(validate_safe_http_url_syntax("/media/abc", Some("/")).is_ok());
        assert!(validate_safe_http_url_syntax("http://127.0.0.1/admin", None).is_err());
        assert!(validate_safe_http_url_syntax("http://169.254.169.254/latest", None).is_err());
        assert!(validate_safe_http_url_syntax("http://0x7f000001/", None).is_err());
        assert!(validate_safe_http_url_syntax("http://localhost:8080", None).is_err());
        assert!(
            validate_http_base_url("http://localhost:8080/").unwrap() == "http://localhost:8080"
        );
        assert!(validate_http_base_url("https://cdn.tyyoj.org?x=1").is_err());
    }

    #[test]
    fn test_path_and_natural_sort() {
        assert_eq!(
            sanitize_relative_path(r"TEST01\trappingrain.INP").unwrap(),
            "TEST01/trappingrain.INP"
        );
        assert!(sanitize_relative_path("../etc/passwd").is_err());
        assert!(sanitize_relative_path("/etc/passwd").is_err());
        assert!(sanitize_relative_path(r"C:\Windows\win.ini").is_err());
        assert!(sanitize_relative_path(".staging/foo").is_err());
        assert!(sanitize_single_filename("../a.inp", 128, false).is_err());
        assert_eq!(natural_cmp("TEST2", "TEST10"), Ordering::Less);
        assert_eq!(truncate_utf8_preview("hello", 10), "hello");
        assert_eq!(
            truncate_utf8_preview("xin chào 🌍!", 6),
            "xin ch...[truncated]"
        );
    }
}
