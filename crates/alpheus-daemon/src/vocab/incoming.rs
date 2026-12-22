//! What a client asks the notification server to show: the decoded `Notify` call.
//!
//! See: docs/features/notifications.md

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
