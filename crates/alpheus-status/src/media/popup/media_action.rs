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
    /// This player becomes the active one, by bus name.
    Pin(String),
}
