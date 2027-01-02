//! `TimerVerb`, `--timer`'s verb, and the shortest and longest countdown.

/// The shortest and the longest countdown `--timer start` asks for, in seconds.
pub const TIMER_MIN_SECS: u32 = 1;

pub const TIMER_MAX_SECS: u32 = 86_400;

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

/// `--timer`'s verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerVerb {
    /// A countdown of this many seconds (`TIMER_MIN_SECS..=TIMER_MAX_SECS`).
    Start(u32),
    Pomodoro,
    Stopwatch,
    Pause,
    Resume,
    Toggle,
    Stop,
    Skip,
    /// Opens or closes the popup.
    Popup,
    /// Schedules a shutdown this many seconds from now (`TIMER_MIN_SECS..=TIMER_MAX_SECS`),
    /// replacing any pending one. It runs alongside the timer.
    Shutdown(u32),
    /// Cancels the scheduled shutdown.
    ShutdownCancel,
}

impl TimerVerb {
    /// The word after `timer` (wire) and `--timer` (command line); `start` for a countdown.
    pub fn word(self) -> &'static str {
        match self {
            TimerVerb::Start(_) => "start",
            TimerVerb::Pomodoro => "pomodoro",
            TimerVerb::Stopwatch => "stopwatch",
            TimerVerb::Pause => "pause",
            TimerVerb::Resume => "resume",
            TimerVerb::Toggle => "toggle",
            TimerVerb::Stop => "stop",
            TimerVerb::Skip => "skip",
            TimerVerb::Popup => "popup",
            TimerVerb::Shutdown(_) => "shutdown",
            TimerVerb::ShutdownCancel => "shutdown-cancel",
        }
    }

    /// Every word but `start` and `shutdown`, which carry a duration.
    pub fn parse_word(s: &str) -> Option<TimerVerb> {
        [
            TimerVerb::Pomodoro,
            TimerVerb::Stopwatch,
            TimerVerb::Pause,
            TimerVerb::Resume,
            TimerVerb::Toggle,
            TimerVerb::Stop,
            TimerVerb::Skip,
            TimerVerb::Popup,
            TimerVerb::ShutdownCancel,
        ]
        .into_iter()
        .find(|v| v.word() == s)
    }
}
