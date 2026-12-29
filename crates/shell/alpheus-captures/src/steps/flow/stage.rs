//! `Stage`, where a capture stands.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use crate::pixels::rect::Rect;

/// Where a capture stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    #[default]
    Idle,
    /// The selector is open.
    Selecting,
    /// The selector (or nothing, for a whole screen) is gone; the compositor has not yet confirmed
    /// it. The area, none for the whole screen.
    Settling(Option<Rect>),
    /// A frame was asked.
    Grabbing,
    /// The colour picker is open over the frozen frame.
    Picking,
    /// The worker encodes and delivers (or copies the picked value, or the tool's result).
    Encoding,
    /// The external tool (annotation, text recognition) runs: as long as the user keeps it open.
    Tool,
}
