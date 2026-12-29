//! Tests of the state file's lines (`saved.rs`): the round trip, and what a hostile text is refused for.

use super::support::{T0, running_countdown, running_pomodoro, shutdown_in};
use crate::focus::phase::Phase;
use crate::focus::run::Run;
use crate::focus::saved::saved_pair;
use crate::focus::timer::{MAX_MS, Timer};

/// One timer of every kind, running and paused, for the state file's round trip.
fn a_timer_in_every_state() -> Vec<Timer> {
    use Phase::*;
    let mut v = vec![
        running_countdown(T0 + 1_500_000, 1_500_000),
        Timer::Countdown { run: Run::Paused(1_440_000), total: 1_500_000 },
        Timer::Stopwatch { run: Run::Running(T0 - 5_000) },
        Timer::Stopwatch { run: Run::Paused(61_000) },
    ];
    for (phase, round) in [(Work, 1), (ShortBreak, 12), (LongBreak, 4)] {
        v.push(running_pomodoro(T0 + 60_000, phase, round));
        v.push(Timer::Pomodoro { run: Run::Paused(60_000), phase, round });
    }
    v
}

#[test]
fn the_saved_line_round_trips() {
    for t in a_timer_in_every_state() {
        let line = t.saved().expect("saved");
        assert!(!line.contains('\n'), "one line: {line}");
        assert_eq!(Timer::parse_saved(&line, T0), Some(t), "{line}");
        assert_eq!(Timer::parse_saved(&format!("{line}\n"), T0), Some(t), "with its newline");
    }
    assert_eq!(Timer::Idle { done: false }.saved(), None);
    assert_eq!(Timer::Idle { done: true }.saved(), None);
    assert_eq!(running_countdown(T0 + 5, 7).saved().as_deref(), Some(&*format!("countdown running {} 7", T0 + 5)));
    assert_eq!(running_pomodoro(9, Phase::ShortBreak, 2).saved().as_deref(), Some("pomodoro running 9 short 2"));
    assert_eq!(Timer::Stopwatch { run: Run::Paused(3) }.saved().as_deref(), Some("stopwatch paused 3"));
}

#[test]
fn parse_saved_refuses_what_is_out_of_bounds() {
    // 25 hours: the furthest a running end may be from now and still be believed.
    let h25 = 25 * 3_600_000;
    let bad = [
        format!("countdown running {} 1000", T0 + h25 + 1),
        "countdown paused 2000 1000".to_string(),
        "countdown paused 999 999".to_string(),
        format!("countdown running {} {}", T0 + 5, MAX_MS + 1),
        "countdown paused 1000 1000 extra".to_string(),
        "countdown paused 1000".to_string(),
        "countdown sleeping 1000 1000".to_string(),
        "pomodoro paused 1000 nap 1".to_string(),
        format!("pomodoro running {} work 13", T0 + 1000),
        format!("pomodoro running {} work 0", T0 + 1000),
        format!("pomodoro running {} work", T0 + 1000),
        format!("pomodoro running {} work 1", T0 + h25 + 1),
        format!("pomodoro paused {} work 1", MAX_MS + 1),
        format!("stopwatch paused {}", MAX_MS + 1),
        "stopwatch running 5 extra".to_string(),
        "".to_string(),
        "done".to_string(),
        "countdown running x 1000".to_string(),
        "countdown running +5 1000".to_string(),
        "countdown running -5 1000".to_string(),
        "countdown running 99999999999999999999999 1000".to_string(),
        "idle".to_string(),
    ];
    for b in bad {
        assert_eq!(Timer::parse_saved(&b, T0), None, "{b}");
    }
    // A stopwatch started "in the future" (the clock stepped back) is clamped to now, not dropped.
    for ahead in [T0 + 1, T0 + 3_600_000] {
        assert_eq!(
            Timer::parse_saved(&format!("stopwatch running {ahead}"), T0),
            Some(Timer::Stopwatch { run: Run::Running(T0) }),
            "{ahead}"
        );
    }
    // The bounds themselves are accepted.
    let good = [
        format!("countdown running {} {}", T0 + h25, MAX_MS),
        format!("countdown running {} 1000", T0 - 5_000),
        format!("stopwatch running {T0}"),
        format!("stopwatch paused {MAX_MS}"),
        "countdown paused 1000 1000".to_string(),
    ];
    for g in good {
        assert!(Timer::parse_saved(&g, T0).is_some(), "{g}");
    }
}

#[test]
fn the_state_file_round_trips_both() {
    let s = shutdown_in(80);
    for t in a_timer_in_every_state() {
        let text = saved_pair(&t, Some(&s)).expect("saved");
        assert_eq!(text.lines().count(), 2, "{text}");
        assert_eq!(Timer::parse_pair(&text, T0), Some((t, Some(s))), "{text}");
        assert_eq!(Timer::parse_pair(&format!("{text}\n"), T0), Some((t, Some(s))), "with its newline");
        // The shutdown first reads the same.
        let swapped: Vec<&str> = text.lines().rev().collect();
        assert_eq!(Timer::parse_pair(&swapped.join("\n"), T0), Some((t, Some(s))));
    }
    let idle = Timer::Idle { done: false };
    assert_eq!(saved_pair(&idle, Some(&s)), Some(s.saved()), "the shutdown alone");
    assert_eq!(Timer::parse_pair(&s.saved(), T0), Some((idle, Some(s))));
    assert_eq!(saved_pair(&idle, None), None, "nothing to keep: the file goes");
    assert_eq!(saved_pair(&Timer::Idle { done: true }, None), None);
}

#[test]
fn an_old_state_file_loads_without_a_shutdown() {
    for t in a_timer_in_every_state() {
        let line = t.saved().expect("saved");
        assert_eq!(Timer::parse_pair(&line, T0), Some((t, None)), "{line}");
    }
}

#[test]
fn a_hostile_pair_is_refused_whole() {
    let line = running_countdown(T0 + 5, 7).saved().expect("saved");
    for bad in [
        String::new(),
        "shutdown".to_string(),
        format!("{line}\n{line}"),
        format!("shutdown {T0}\nshutdown {T0}"),
        format!("{line}\nshutdown x"),
        format!("{line}\nshutdown {T0}\n{line}"),
        format!("{line}\nrubbish"),
    ] {
        assert_eq!(Timer::parse_pair(&bad, T0), None, "{bad:?}");
    }
}
