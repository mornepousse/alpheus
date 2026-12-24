//! The timer's durations and words.

use super::support::args;
use crate::args::invocation::{Invocation, request_of};
use crate::args::parse::parse_args;
use crate::args::timer::parse_timer_duration;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::timer::TimerVerb;

/// Durations as typed, in seconds.
#[test]
fn timer_durations_are_read_as_typed() {
    for (text, secs) in [
        ("90s", 90),
        ("25m", 1500),
        ("1h30m", 5400),
        ("1m30s", 90),
        ("25", 1500),
        ("1h", 3600),
        ("24h", 86_400),
        ("1s", 1),
        ("1h1m1s", 3661),
        ("1440", 86_400),
    ] {
        assert_eq!(parse_timer_duration(text), Some(secs), "{text}");
    }
    for text in ["0s", "24h1s", "m", "1.5m", "30s1m", "", "1h30", "0", "1441", "-5m", "+5m", "1m1m", "5x", "h1", "1 m", "9999999"] {
        assert_eq!(parse_timer_duration(text), None, "{text:?}");
    }
}

/// `--timer`'s words, its duration and its usage errors.
#[test]
fn timer_arguments_are_parsed() {
    for (a, v) in [
        (&["--timer", "start", "25m"][..], TimerVerb::Start(1500)),
        (&["--timer", "toggle"], TimerVerb::Toggle),
        (&["--timer", "pomodoro"], TimerVerb::Pomodoro),
        (&["--timer", "stopwatch"], TimerVerb::Stopwatch),
        (&["--timer", "popup"], TimerVerb::Popup),
        (&["--timer", "skip"], TimerVerb::Skip),
        (&["--timer", "shutdown", "1h30m"], TimerVerb::Shutdown(5400)),
        (&["--timer", "shutdown", "90"], TimerVerb::Shutdown(5400)),
        (&["--timer", "shutdown-cancel"], TimerVerb::ShutdownCancel),
    ] {
        assert_eq!(parse_args(&args(a)), Ok(Invocation::Timer(v)), "{a:?}");
        assert_eq!(request_of(Invocation::Timer(v), 0), Ok(Request::Timer(v)));
    }
    for (a, needle) in [
        (&["--timer"][..], "needs start, pomodoro"),
        (&["--timer", "start"], "needs a duration"),
        (&["--timer", "start", "0s"], "from 1 second to 24 hours"),
        (&["--timer", "start", "25h"], "from 1 second to 24 hours"),
        (&["--timer", "shutdown"], "--timer shutdown needs a duration"),
        (&["--timer", "shutdown", "0s"], "--timer shutdown takes"),
        (&["--timer", "shutdown", "25h"], "--timer shutdown takes"),
        (&["--timer", "nap"], "--timer takes start"),
        (&["--timer", "stop", "--close"], "only one of"),
        (&["--toggle", "--timer", "stop"], "only one of"),
        (&["--timer", "stop", "-p", "x"], "--prompt only goes with --dmenu"),
        (&["--timer", "stop", "now"], "unknown option"),
    ] {
        let e = parse_args(&args(a)).unwrap_err();
        assert!(e.contains(needle), "{a:?}: {e}");
    }
}
