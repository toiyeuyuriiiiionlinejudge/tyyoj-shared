//! Shared constants, channel key builders, and input validators for TYYOJ's
//! 5-channel realtime chat system.

use serde::{Deserialize, Serialize};

/// Canonical deterministic channel key for the platform-wide global lobby.
pub const CHAT_CHANNEL_GLOBAL_KEY: &str = "global:lobby";

/// Default maximum character count per chat message.
pub const DEFAULT_CHAT_MAX_MESSAGE_LEN: usize = 4000;

/// Default sliding-window anti-spam message cap.
pub const DEFAULT_CHAT_RATE_LIMIT_COUNT: u32 = 5;

/// Default sliding-window anti-spam duration in seconds.
pub const DEFAULT_CHAT_RATE_LIMIT_WINDOW_SECS: u64 = 5;

/// Built-in curated quick-reaction emoji palette (rendered with zero external CDN assets).
pub const CURATED_CHAT_REACTIONS: &[&str] = &[
    "👍", "❤️", "😂", "😮", "🎉", "🚀", "🔥", "😢", "👀", "✅", "💯", "🧠",
];

/// Supported chat channel scopes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatChannelType {
    Global,
    Dm,
    Org,
    Pvp,
    Contest,
}

impl ChatChannelType {
    /// Returns the database enum string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Dm => "dm",
            Self::Org => "org",
            Self::Pvp => "pvp",
            Self::Contest => "contest",
        }
    }

    /// Parses a channel type string cleanly.
    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "global" => Some(Self::Global),
            "dm" => Some(Self::Dm),
            "org" => Some(Self::Org),
            "pvp" => Some(Self::Pvp),
            "contest" => Some(Self::Contest),
            _ => None,
        }
    }
}

/// User direct-message privacy policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatAllowDm {
    Everyone,
    OrgOnly,
    None,
}

impl ChatAllowDm {
    /// Returns the canonical database string for this DM policy.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::OrgOnly => "org_only",
            Self::None => "none",
        }
    }

    /// Parses a DM privacy preference string.
    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "everyone" => Some(Self::Everyone),
            "org_only" => Some(Self::OrgOnly),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

/// Contest chat visibility policy configured per contest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContestChatMode {
    ClarificationOnly,
    Open,
}

impl ContestChatMode {
    /// Returns the database representation of the contest chat mode.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClarificationOnly => "clarification_only",
            Self::Open => "open",
        }
    }

    /// Parses a contest chat mode string.
    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clarification_only" => Some(Self::ClarificationOnly),
            "open" => Some(Self::Open),
            _ => None,
        }
    }
}

/// Message visibility scope inside chat channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatMessageVisibility {
    Public,
    Announcement,
    Clarification,
}

impl ChatMessageVisibility {
    /// Returns the canonical database string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Announcement => "announcement",
            Self::Clarification => "clarification",
        }
    }

    /// Parses a chat message visibility value.
    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "public" => Some(Self::Public),
            "announcement" => Some(Self::Announcement),
            "clarification" => Some(Self::Clarification),
            _ => None,
        }
    }
}

/// Builds a canonical order-independent DM channel key (`dm:<min_uid>:<max_uid>`).
pub fn dm_channel_key(user_a: i32, user_b: i32) -> String {
    format!("dm:{}:{}", user_a.min(user_b), user_a.max(user_b))
}

/// Builds a canonical organization channel key (`org:<org_id>`).
pub fn org_channel_key(org_id: i32) -> String {
    format!("org:{org_id}")
}

/// Builds a canonical PvP match channel key (`pvp:<match_id>`).
pub fn pvp_channel_key(match_id: &str) -> String {
    format!("pvp:{}", match_id.trim())
}

/// Builds a canonical contest channel key (`contest:<contest_id>`).
pub fn contest_channel_key(contest_id: i32) -> String {
    format!("contest:{contest_id}")
}

/// Validates and normalizes chat message content before persistence.
pub fn validate_chat_message_content(
    raw: &str,
    max_len: usize,
    has_attachment: bool,
) -> Result<String, &'static str> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim().to_string();
    if trimmed.is_empty() && !has_attachment {
        return Err("Message content cannot be empty without an image attachment.");
    }
    let effective_limit = max_len.max(1);
    if trimmed.chars().count() > effective_limit {
        return Err("Message exceeds maximum allowed character length.");
    }
    for ch in trimmed.chars() {
        if ch.is_control() && ch != '\n' && ch != '\t' {
            return Err("Message contains disallowed control characters.");
        }
    }
    Ok(trimmed)
}

/// Validates a reaction emoji payload (prevents XSS payloads, whitespace, and oversized strings).
pub fn validate_chat_reaction_emoji(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Reaction emoji cannot be empty.");
    }
    if trimmed.len() > 32 || trimmed.chars().count() > 12 {
        return Err("Reaction emoji is too long.");
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '<' | '>' | '&' | '"' | '\'' | '/' | '\\')
    }) {
        return Err("Reaction emoji contains invalid characters.");
    }
    if trimmed.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err("Reaction must be an emoji symbol.");
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_channel_keys_are_deterministic() {
        assert_eq!(dm_channel_key(42, 7), "dm:7:42");
        assert_eq!(dm_channel_key(7, 42), "dm:7:42");
        assert_eq!(org_channel_key(9), "org:9");
        assert_eq!(pvp_channel_key("abc-123"), "pvp:abc-123");
        assert_eq!(contest_channel_key(5), "contest:5");
    }

    #[test]
    fn message_validation_enforces_empty_length_and_controls() {
        assert!(validate_chat_message_content("   \n ", 4000, false).is_err());
        assert_eq!(
            validate_chat_message_content("   ", 4000, true).unwrap(),
            ""
        );
        assert!(validate_chat_message_content("hello\0world", 4000, false).is_err());
        assert!(validate_chat_message_content("12345", 4, false).is_err());
        assert_eq!(
            validate_chat_message_content("  hello\r\n```cpp\nint x;\n```  ", 4000, false).unwrap(),
            "hello\n```cpp\nint x;\n```"
        );
    }

    #[test]
    fn reaction_validation_allows_unicode_and_blocks_xss() {
        for emoji in CURATED_CHAT_REACTIONS {
            assert_eq!(validate_chat_reaction_emoji(emoji).unwrap(), *emoji);
        }
        assert_eq!(validate_chat_reaction_emoji("❤️").unwrap(), "❤️");
        assert!(validate_chat_reaction_emoji("<script>").is_err());
        assert!(validate_chat_reaction_emoji("👍 👍").is_err());
        assert!(validate_chat_reaction_emoji("abc").is_err());
    }
}
