//! `Reply`, what the daemon answers.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// toggle / close / dnd / clear-notifications / osd / quick handled.
    Done,
    /// dmenu: the chosen line, or the typed text when nothing matched.
    Chosen(String),
    /// dmenu with `index`: the chosen line's 0-based position in the order the client sent the
    /// lines; None for typed text that matched no line (the client prints -1, as fuzzel does).
    Index(Option<usize>),
    /// dmenu: Escape, toggle, close, focus lost, output gone.
    Cancelled,
    /// dmenu refused: another dmenu is already open.
    Busy,
    Error(String),
    /// `outputs`: the encoded snapshot (`displays::wire::encode_snapshot`).
    Outputs(String),
    /// `shield status`: the text to print (`MAX_SHIELD_BODY` bytes at most).
    Shield(String),
    /// `battery`: the encoded body (`wire::battery`).
    Battery(String),
    /// `night-light`: the encoded body (`wire::night`).
    NightLight(String),
    /// `shield devices`: the encoded body (`wire::shield`).
    ShieldDevices(String),
    /// `settings`, `settings apps`, `settings toml`: the encoded body (`wire::settings`).
    Settings(String),
    /// `settings check` of a change that makes the daemon restart itself: why, in one phrase.
    Restart(String),
}
