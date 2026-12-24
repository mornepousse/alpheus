//! `ChipLook`, how the timer chip is drawn.

/// How the chip is drawn, which the bar turns into colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipLook {
    Idle,
    Running,
    Paused,
    Done,
    /// A scheduled shutdown is in its last minute.
    Warn,
}
