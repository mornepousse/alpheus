//! The words after `--timer`: a duration as typed, or one of the timer's verbs.

use super::options::utf8;
use alpheus_common::launcher_ipc::verbs::timer::{TIMER_MAX_SECS, TIMER_MIN_SECS, TimerVerb};
use std::ffi::OsString;

/// A `--timer` duration as typed, in seconds: `90s`, `25m`, `1h30m` (hours, then minutes, then
/// seconds, each at most once) or a bare number of minutes; one second to a day. Anything else
/// (a fraction, a sign, another order, no unit after digits but the bare form) is None.
pub fn parse_timer_duration(s: &str) -> Option<u32> {
    let secs = if s.bytes().all(|b| b.is_ascii_digit()) { digits(s)?.checked_mul(60)? } else { units(s)? };
    u32::try_from(secs).ok().filter(|s| (TIMER_MIN_SECS..=TIMER_MAX_SECS).contains(s))
}

/// Plain decimal digits, at most six (a day is 1,440 minutes or 86,400 seconds).
fn digits(s: &str) -> Option<u64> {
    if s.is_empty() || s.len() > 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// `1h30m20s` and its parts, in that order, each at most once.
fn units(s: &str) -> Option<u64> {
    let (mut rest, mut total, mut last) = (s, 0u64, 0u8);
    while !rest.is_empty() {
        let at = rest.find(|c: char| !c.is_ascii_digit())?;
        let (n, unit) = (digits(&rest[..at])?, rest.as_bytes()[at]);
        let (rank, factor) = match unit {
            b'h' => (1, 3600),
            b'm' => (2, 60),
            b's' => (3, 1),
            _ => return None,
        };
        if rank <= last {
            return None;
        }
        last = rank;
        total = total.checked_add(n.checked_mul(factor)?)?;
        rest = &rest[at + 1..];
    }
    Some(total)
}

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
