//! `Incoming`, what a client asks the server to show, and the tags of the daemon's own notices.

use super::action::Action;
use super::urgency::Urgency;

/// The failed units notice's tag.
pub const FAILED_TAG: &str = "failed";
/// The battery alerts' tag: a critical alert replaces the low one.
pub const BATTERY_TAG: &str = "battery";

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
    /// Standard `value` hint (0..=100), drawn as a progress bar in the bubble.
    pub value: Option<u8>,
}
