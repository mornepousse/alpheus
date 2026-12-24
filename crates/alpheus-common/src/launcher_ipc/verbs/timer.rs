//! `TimerVerb`, `--timer`'s verb, and the shortest and longest countdown.

/// The shortest and the longest countdown `--timer start` asks for, in seconds.
pub const TIMER_MIN_SECS: u32 = 1;

pub const TIMER_MAX_SECS: u32 = 86_400;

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
