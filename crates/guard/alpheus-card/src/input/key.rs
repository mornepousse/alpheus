//! `Key`, a key as the card's field reads it.

pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
    /// Ctrl+U: clear what is typed (the lock screen's meaning of the chord).
    ClearLine,
    Text(char),
}
