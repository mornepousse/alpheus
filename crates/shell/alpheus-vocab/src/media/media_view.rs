//! `MediaView`, what the bar shows of the active player.

/// What the bar shows: `▶`/`⏸` and the title, already truncated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaView {
    pub playing: bool,
    pub title: String,
}
