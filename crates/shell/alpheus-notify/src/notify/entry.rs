//! `Entry`, one notification as the bubbles and the panel show it.

use alpheus_vocab::notify::action::Action;
use alpheus_vocab::notify::urgency::Urgency;

/// One notification, as the bubbles and the panel show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u32,
    /// Bumped by each replacement: a click carries the revision it saw.
    pub revision: u32,
    /// `desktop-entry`, else the app name: keys the bucket, the merge window, the tag and the glyph.
    pub identity: String,
    /// The name shown: the app name, else the identity.
    pub app: String,
    pub glyph: char,
    pub summary: String,
    pub body: String,
    pub actions: Vec<Action>,
    pub urgency: Urgency,
    /// When it arrived, in local minutes since 1970 (`clock::local_minutes`): "14:02" today,
    /// "Oct 8" on another day.
    pub at: u32,
    /// It has a bubble (shown or waiting).
    pub live: bool,
    pub read: bool,
    pub resident: bool,
    /// Standard `value` hint (0..=100), drawn as a progress bar in the bubble.
    pub value: Option<u8>,
}
