//! `ShutdownChoice`, what the Tools menu, a verb or the popup asks of the shutdown, and the label that names one.

use crate::focus::timer::MINUTE_MS;
use alpheus_bar::launch::shutdown::SHUTDOWN_CANCEL;
use alpheus_config::panels::timer_config::SHUTDOWN_DURATIONS;

/// What the Tools menu, a verb or the popup asks of the shutdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownChoice {
    Cancel,
    /// Power off after this many milliseconds, replacing any shutdown pending.
    After(u64),
}

/// What a chosen label asks for: the cancel (whatever time it carries) or a duration; None for any
/// other text.
pub fn choice_of(label: &str) -> Option<ShutdownChoice> {
    if label.starts_with(SHUTDOWN_CANCEL) {
        return Some(ShutdownChoice::Cancel);
    }
    SHUTDOWN_DURATIONS.iter().find(|(l, _)| *l == label).map(|(_, minutes)| ShutdownChoice::After(minutes * MINUTE_MS))
}
