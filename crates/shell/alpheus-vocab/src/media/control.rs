//! `Control`, what a click or a key asks the active player.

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
