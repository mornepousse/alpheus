//! `CallError`, how a call fails.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// No answer within TIMEOUT.
    Timeout,
    /// The connection closed before the answer.
    Disconnected,
    /// A D-Bus error reply, by name ("org.freedesktop.DBus.Error.UnknownMethod"…).
    Remote(String),
    /// An answer whose body is not what the call expects (the codec).
    BadReply(String),
}

impl CallError {
    /// A fixed word for a log line: a remote error's name and a codec's text come from outside.
    pub fn word(&self) -> &'static str {
        match self {
            CallError::Timeout => "no answer within 2 s",
            CallError::Disconnected => "the session bus closed",
            CallError::Remote(_) => "refused",
            CallError::BadReply(_) => "unexpected reply",
        }
    }
}
