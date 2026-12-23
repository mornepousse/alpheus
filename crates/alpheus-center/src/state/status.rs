//! `Status`, the last message, error and warning.

/// What the status shows: the last message (the classic layout's status line, the foot of the
/// rail), the last action's error and the startup warning (the status line, the rail's header).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    pub last: Option<String>,
    /// Last action error; cleared on the next success.
    pub error: Option<String>,
    /// Startup warning (config, theme, keys): persistent.
    pub warning: Option<String>,
}
