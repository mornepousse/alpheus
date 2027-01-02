//! `timer 15m tea` and `in 20m call` in All: one row first that starts a named countdown.

use super::launcher::{launcher, typed};
use crate::matching::source::Source;
use crate::matching::timer_query::{TimerAsk, duration_text, timer_ask};
use crate::state::activation::Activation;
use crate::state::launcher::*;

#[expect(clippy::unnecessary_wraps, reason = "compared with `timer_ask`'s answer")]
fn ask(secs: u32, label: &str) -> Option<TimerAsk> {
    Some(TimerAsk { secs, label: label.into() })
}

#[test]
fn a_timer_query_is_a_word_a_duration_and_a_label() {
    assert_eq!(timer_ask("timer 15m tea"), ask(900, "tea"));
    assert_eq!(timer_ask("Timer 1h30m  the  long one "), ask(5400, "the long one"));
    assert_eq!(timer_ask("timer 15"), ask(900, ""), "bare minutes, as --timer start reads them");
    assert_eq!(timer_ask("in 20m call"), ask(1200, "call"));
    assert_eq!(timer_ask("timer 90s \u{7}x\u{200b}y"), ask(90, "xy"), "no control or invisible character");
    let long = "é".repeat(40);
    assert_eq!(timer_ask(&format!("timer 1m {long}")), ask(60, &"é".repeat(32)), "32 characters at most");
    for q in ["timer", "timer ", "timer tea", "timer 0s", "timer 25h", "timers 5m", "in 20 minutes", "in 20", "5m timer", " timer 5m"] {
        assert_eq!(timer_ask(q), None, "{q:?}");
    }
}

#[test]
fn a_duration_reads_as_typed() {
    for (secs, text) in [(90, "1m30s"), (900, "15m"), (3600, "1h"), (5400, "1h30m"), (45, "45s"), (3601, "1h1s")] {
        assert_eq!(duration_text(secs), text);
    }
}

fn with_timer() -> Launcher {
    let mut l = launcher();
    l.offer_timer(true);
    l
}

#[test]
fn the_row_is_first_and_enter_asks_for_the_countdown() {
    let mut l = with_timer();
    typed(&mut l, "timer 15m tea");
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Timer));
    assert_eq!(l.key(Key::Enter), Outcome::Activate(Activation::Timer { secs: 900, label: "tea".into() }));
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Activate(Activation::Timer { secs: 900, label: "tea".into() }));
    l.key(Key::Backspace);
    l.key(Key::CtrlU);
    assert_eq!(l.timer, None, "the row leaves with the words");
}

#[test]
fn no_row_without_the_timer_or_outside_all() {
    let mut l = launcher();
    typed(&mut l, "timer 15m tea");
    assert!(!l.results.iter().any(|h| h.source == Source::Timer), "the timer module is off");
    let mut l = with_timer();
    l.key(Key::Tab);
    typed(&mut l, "timer 15m");
    assert!(!l.results.iter().any(|h| h.source == Source::Timer), "Apps lists apps");
}

#[test]
fn a_named_timer_is_never_kept_in_the_query_history() {
    let mut l = with_timer();
    typed(&mut l, "timer 15m tea");
    assert!(!l.keeps_query(&Activation::Timer { secs: 900, label: "tea".into() }));
}
