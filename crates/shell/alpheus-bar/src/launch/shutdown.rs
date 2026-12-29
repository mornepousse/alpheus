//! The scheduled shutdown's words: the chip's minutes and the Tools menu's choices. The minutes are
//! written as the timer's chip writes them.
//!
//! Never: decide anything (the timer's model reads a choice back and owns the deadline).

use alpheus_config::panels::timer_config::SHUTDOWN_DURATIONS;

/// What the cancel choice starts with: the label may carry the time left after it.
pub const SHUTDOWN_CANCEL: &str = "Cancel shutdown";

/// A number of minutes as the timer's chip writes it: `25m`, `1h05`.
pub fn minutes_text(minutes: u64) -> String {
    // `{:02}` pads to two digits, so five minutes past the hour reads `05`.
    if minutes < 60 { format!("{minutes}m") } else { format!("{}h{:02}", minutes / 60, minutes % 60) }
}

/// The Tools menu's choices for the shutdown, in order: while one is pending (`pending_left`, in
/// milliseconds), a first choice that cancels it and says when it was due (`Cancel shutdown (in
/// 1h20)`), then the five durations.
pub fn shutdown_labels(pending_left: Option<u64>) -> Vec<String> {
    let mut out = Vec::with_capacity(SHUTDOWN_DURATIONS.len() + 1);
    if let Some(left) = pending_left {
        out.push(format!("{SHUTDOWN_CANCEL} (in {})", minutes_text(left.div_ceil(60_000))));
    }
    out.extend(SHUTDOWN_DURATIONS.iter().map(|(label, _)| (*label).to_string()));
    out
}
