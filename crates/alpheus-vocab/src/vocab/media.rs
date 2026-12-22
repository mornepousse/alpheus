//! What the bar shows of the active player, and what a click asks it.
//!
//! See: docs/features/media.md

/// What the bar shows: `▶`/`⏸` and the title, already truncated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaView {
    pub playing: bool,
    pub title: String,
}

/// What a click or a key asks the active player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    PlayPause,
    /// An explicit `Pause` or `Play`, which only the automatic behaviours send (never a click).
    Pause,
    Play,
    Next,
    Previous,
}
