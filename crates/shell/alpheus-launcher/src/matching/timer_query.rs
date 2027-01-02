//! `timer 15m tea`, `in 20m call`: a query that asks for a named countdown. Pure; the label is the
//! user's own words and is never logged.

use alpheus_ipc::launcher_ipc::verbs::timer::parse_timer_duration;
use std::fmt::Write as _;

/// The most characters of a label.
const LABEL_CHARS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TimerAsk {
    pub secs: u32,
    /// Empty without one.
    pub label: String,
}

/// `query` read as `timer <duration> [label]` or `in <duration> [label]`, the duration as
/// `--timer start` takes it; `in` wants its unit, so that a count is not read as minutes.
pub(crate) fn timer_ask(query: &str) -> Option<TimerAsk> {
    let (word, rest) = query.split_once(' ')?;
    let unit_needed = if word.eq_ignore_ascii_case("timer") {
        false
    } else if word.eq_ignore_ascii_case("in") {
        true
    } else {
        return None;
    };
    let mut words = rest.split_whitespace();
    let duration = words.next()?;
    if unit_needed && duration.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secs = parse_timer_duration(duration)?;
    let label: Vec<&str> = words.collect();
    let shown =
        label.join(" ").chars().filter(|c| !c.is_control() && !alpheus_base::text::invisible(*c)).take(LABEL_CHARS).collect::<String>();
    Some(TimerAsk { secs, label: shown.trim_end().to_string() })
}

/// `secs` as one would type it: `1h30m`, `15m`, `90s` reads `1m30s`.
pub(crate) fn duration_text(secs: u32) -> String {
    let parts = [(secs / 3600, 'h'), (secs / 60 % 60, 'm'), (secs % 60, 's')];
    let mut out = String::new();
    for (n, unit) in parts.into_iter().filter(|(n, _)| *n > 0) {
        let _ = write!(out, "{n}{unit}");
    }
    out
}
