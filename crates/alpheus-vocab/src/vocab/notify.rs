//! The notifications' vocabulary: what a client asks the server to show (the decoded `Notify`
//! call), and what the bell shows.
//!
//! See: docs/features/notifications.md

/// The failed units notice's tag.
pub const FAILED_TAG: &str = "failed";
/// The battery alerts' tag: a critical alert replaces the low one.
pub const BATTERY_TAG: &str = "battery";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

impl Urgency {
    /// The `urgency` hint (a byte, or any integer a client sends instead), clamped to 0..=2.
    pub fn from_level(n: i64) -> Urgency {
        match n {
            ..=0 => Urgency::Low,
            1 => Urgency::Normal,
            _ => Urgency::Critical,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub key: String,
    pub label: String,
}

/// What the codec decodes from a Notify call (already capped and cleaned by the `*_text` cleaners).
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    pub app_name: String,
    pub replaces_id: u32,
    pub summary: String,
    pub body: String,
    pub actions: Vec<Action>,
    pub urgency: Urgency,
    pub expire_ms: i32,
    pub desktop_entry: Option<String>,
    pub category: Option<String>,
    pub transient: bool,
    pub resident: bool,
    /// `x-canonical-private-synchronous`.
    pub tag: Option<String>,
}

/// What the bell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyView {
    pub unread: u16,
    pub dnd: bool,
    /// The name is ours (another server, mako, holds it otherwise).
    pub serving: bool,
}
