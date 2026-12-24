//! `Action`, what a key asks of the session.

/// What a key asks of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Redraw,
    Submit,
    /// Enter on an attempt longer than the buffer: nothing is sent, the field is cleared; the
    /// session calls `too_long(now)` and arms the message timer, as for a wrong password.
    TooLong,
}
