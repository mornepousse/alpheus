//! `MediaAction`, what a key or a press on the media popup asks the daemon to do.

use alpheus_vocab::media::control::Control;

#[derive(Debug, Clone, PartialEq, Eq)]
/// What a key or a press asks `app.rs` to do.
pub enum MediaAction {
    Nothing,
    Redraw,
    Close,
    /// To the active player (`Mpris::control`, which checks the capability again).
    Control(Control),
    /// Relative seek in microseconds (`Mpris::seek`, only when `CanSeek` is true).
    Seek(i64),
    /// Seek to an absolute track position in microseconds (clicked on the progress bar).
    SeekTo(u64),
    /// This player becomes the active one, by bus name.
    Pin(String),
}
