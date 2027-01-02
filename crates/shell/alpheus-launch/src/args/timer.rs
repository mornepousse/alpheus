//! The words after `--timer`: a duration as typed, or one of the timer's verbs.

use super::options::utf8;
use alpheus_ipc::launcher_ipc::verbs::timer::{TimerVerb, parse_timer_duration};
use std::ffi::OsString;

/// The words after `--timer`: `start DURATION`, or one of `TimerVerb::parse_word`'s.
pub(super) fn timer_arg<'a>(it: &mut impl Iterator<Item = &'a OsString>) -> Result<TimerVerb, String> {
    const WORDS: &str = "start, pomodoro, stopwatch, pause, resume, toggle, stop, skip, popup, shutdown or shutdown-cancel";
    let word = utf8(it.next().ok_or_else(|| format!("--timer needs {WORDS}"))?)?;
    if word == "start" {
        let value = utf8(it.next().ok_or("--timer start needs a duration (90s, 25m, 1h30m or minutes)")?)?;
        return parse_timer_duration(value)
            .map(TimerVerb::Start)
            .ok_or_else(|| format!("--timer start takes 90s, 25m, 1h30m or minutes, from 1 second to 24 hours, not {value:?}"));
    }
    if word == "shutdown" {
        let value = utf8(it.next().ok_or("--timer shutdown needs a duration (90s, 25m, 1h30m or minutes)")?)?;
        return parse_timer_duration(value)
            .map(TimerVerb::Shutdown)
            .ok_or_else(|| format!("--timer shutdown takes 90s, 25m, 1h30m or minutes, from 1 second to 24 hours, not {value:?}"));
    }
    TimerVerb::parse_word(word).ok_or_else(|| format!("--timer takes {WORDS}, not {word:?}"))
}
