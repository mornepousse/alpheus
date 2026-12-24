//! Tests of the timer's model (`mod.rs`): every change, the ends, the chip, the next deadline, the
//! state file's line and the notification texts. No clock, no file, no daemon: each test passes
//! the time it wants.

use super::support::{L, T0, running_countdown, running_pomodoro, shutdown_in};
use crate::focus::change::Change;
use crate::focus::end::End;
use crate::focus::lengths::Lengths;
use crate::focus::phase::Phase;
use crate::focus::run::Run;
use crate::focus::saved::saved_pair;
use crate::focus::timer::{MAX_MS, MINUTE_MS, SECOND_MS, Timer};
use alpheus_config::panels::timer_config::TimerConfig;

#[test]
fn a_countdown_starts_pauses_resumes_takes_a_minute_and_stops() {
    let t = Timer::Idle { done: false }.apply(Change::Countdown(1_500_000), &L, T0);
    assert_eq!(t, running_countdown(T0 + 1_500_000, 1_500_000));
    let p = t.apply(Change::Pause, &L, T0 + 60_000);
    assert_eq!(p, Timer::Countdown { run: Run::Paused(1_440_000), total: 1_500_000 });
    let r = p.apply(Change::Resume, &L, T0 + 100_000);
    assert_eq!(r, running_countdown(T0 + 1_540_000, 1_500_000));
    assert_eq!(r.apply(Change::Add(60_000), &L, T0 + 100_000), running_countdown(T0 + 1_600_000, 1_560_000));
    // Capped: the total never exceeds a day.
    let big = running_countdown(T0 + MAX_MS - 10_000, MAX_MS - 10_000);
    assert_eq!(big.apply(Change::Add(60_000), &L, T0), running_countdown(T0 + MAX_MS, MAX_MS));
    let full = running_countdown(T0 + MAX_MS, MAX_MS);
    assert_eq!(full.apply(Change::Add(60_000), &L, T0), full, "nothing to add");
    assert_eq!(t.apply(Change::Toggle, &L, T0 + 60_000), p);
    assert_eq!(p.apply(Change::Toggle, &L, T0 + 100_000), r);
    assert_eq!(t.apply(Change::Stop, &L, T0), Timer::Idle { done: false });
    let idle = Timer::Idle { done: false };
    assert_eq!(idle.apply(Change::Pause, &L, T0), idle, "nothing to pause");
    assert_eq!(idle.apply(Change::Resume, &L, T0), idle);
    assert_eq!(idle.apply(Change::Toggle, &L, T0), idle);
    assert_eq!(idle.apply(Change::Countdown(0), &L, T0), running_countdown(T0 + SECOND_MS, SECOND_MS));
    assert_eq!(idle.apply(Change::Countdown(MAX_MS + 1), &L, T0), running_countdown(T0 + MAX_MS, MAX_MS));
}

#[test]
fn a_new_start_replaces_whatever_runs_and_seen_clears_done() {
    let running = running_countdown(T0 + 5_000, 5_000);
    assert_eq!(running.apply(Change::Stopwatch, &L, T0), Timer::Stopwatch { run: Run::Running(T0) });
    assert_eq!(running.apply(Change::Pomodoro, &L, T0), running_pomodoro(T0 + L.work, Phase::Work, 1));
    let done = Timer::Idle { done: true };
    assert_eq!(done.apply(Change::Seen, &L, T0), Timer::Idle { done: false });
    assert_eq!(done.apply(Change::Stop, &L, T0), Timer::Idle { done: false });
    assert_eq!(running.apply(Change::Seen, &L, T0), running);
    assert_eq!(done.apply(Change::Countdown(60_000), &L, T0), running_countdown(T0 + 60_000, 60_000));
}

#[test]
fn add_and_skip_in_the_wrong_mode_change_nothing() {
    let sw = Timer::Stopwatch { run: Run::Running(T0) };
    let pm = running_pomodoro(T0 + 1000, Phase::Work, 1);
    let cd = running_countdown(T0 + 5_000, 5_000);
    let idle = Timer::Idle { done: false };
    for t in [sw, pm, idle] {
        assert_eq!(t.apply(Change::Add(60_000), &L, T0), t, "Add on {}", t.word());
    }
    for t in [sw, cd, idle] {
        assert_eq!(t.apply(Change::Skip, &L, T0), t, "Skip on {}", t.word());
    }
}

#[test]
fn add_on_a_paused_countdown_adds_to_left_and_total() {
    let p = Timer::Countdown { run: Run::Paused(30_000), total: 60_000 };
    assert_eq!(p.apply(Change::Add(60_000), &L, T0), Timer::Countdown { run: Run::Paused(90_000), total: 120_000 });
    let near = Timer::Countdown { run: Run::Paused(MAX_MS - 5_000), total: MAX_MS - 1_000 };
    assert_eq!(
        near.apply(Change::Add(60_000), &L, T0),
        Timer::Countdown { run: Run::Paused(MAX_MS - 4_000), total: MAX_MS },
        "capped by the total's room"
    );
}

#[test]
fn skip_on_a_paused_pomodoro_starts_the_next_phase_running() {
    let p = Timer::Pomodoro { run: Run::Paused(10_000), phase: Phase::Work, round: 2 };
    assert_eq!(p.apply(Change::Skip, &L, T0), running_pomodoro(T0 + L.short, Phase::ShortBreak, 2));
    let b = Timer::Pomodoro { run: Run::Paused(10_000), phase: Phase::ShortBreak, round: 2 };
    assert_eq!(b.apply(Change::Skip, &L, T0), running_pomodoro(T0 + L.work, Phase::Work, 3));
}

#[test]
fn the_stopwatch_counts_and_caps() {
    let s = Timer::Idle { done: false }.apply(Change::Stopwatch, &L, T0);
    assert_eq!(s, Timer::Stopwatch { run: Run::Running(T0) });
    assert_eq!(s.elapsed(T0 + 61_000), Some(61_000));
    assert_eq!(s.left(T0 + 61_000), None);
    let p = s.apply(Change::Pause, &L, T0 + 61_000);
    assert_eq!(p, Timer::Stopwatch { run: Run::Paused(61_000) });
    assert_eq!(p.elapsed(T0 + 99_999_999), Some(61_000), "paused: frozen");
    assert_eq!(p.apply(Change::Resume, &L, T0 + 90_000), Timer::Stopwatch { run: Run::Running(T0 + 29_000) });
    assert_eq!(s.due(&L, T0 + MAX_MS - 1), (s, None));
    assert_eq!(s.due(&L, T0 + MAX_MS), (Timer::Stopwatch { run: Run::Paused(MAX_MS) }, Some(End::StopwatchCap)));
    assert_eq!(s.elapsed(T0 + MAX_MS + 5_000), Some(MAX_MS), "never above a day");
}

#[test]
fn pomodoro_runs_its_rounds_then_ends() {
    use Phase::*;
    // Chains `due` at each end; returns the Ends seen and the last state.
    fn run(l: &Lengths) -> (Vec<End>, Timer) {
        let mut t = Timer::Idle { done: false }.apply(Change::Pomodoro, l, T0);
        let mut now = T0;
        let mut ends = Vec::new();
        for _ in 0..100 {
            let Timer::Pomodoro { run: Run::Running(end), .. } = t else {
                break;
            };
            now = end;
            let (n, e) = t.due(l, now);
            ends.extend(e);
            t = n;
        }
        let _ = now;
        (ends, t)
    }
    let (ends, last) = run(&L);
    assert_eq!(
        ends,
        vec![
            End::WorkDone { next: ShortBreak },
            End::BreakDone { round: 2 },
            End::WorkDone { next: ShortBreak },
            End::BreakDone { round: 3 },
            End::WorkDone { next: ShortBreak },
            End::BreakDone { round: 4 },
            End::WorkDone { next: LongBreak },
            End::SetDone { rounds: 4 },
        ]
    );
    assert_eq!(last, Timer::Idle { done: true });
    let one = Lengths { rounds: 1, ..L };
    let (ends, last) = run(&one);
    assert_eq!(ends, vec![End::WorkDone { next: LongBreak }, End::SetDone { rounds: 1 }]);
    assert_eq!(last, Timer::Idle { done: true });
    let twelve = Lengths { rounds: 12, ..L };
    let (ends, _) = run(&twelve);
    assert_eq!(ends.iter().filter(|e| matches!(e, End::WorkDone { .. })).count(), 12);
    assert_eq!(ends.last(), Some(&End::SetDone { rounds: 12 }));
    // Skip: no End, and the long break's skip ends the set without `done`.
    let w1 = running_pomodoro(T0 + L.work, Work, 1);
    assert_eq!(w1.apply(Change::Skip, &L, T0 + 5), running_pomodoro(T0 + 5 + L.short, ShortBreak, 1));
    let last_work = running_pomodoro(T0 + L.work, Work, 4);
    assert_eq!(last_work.apply(Change::Skip, &L, T0), running_pomodoro(T0 + L.long, LongBreak, 4));
    let long = running_pomodoro(T0 + L.long, LongBreak, 4);
    assert_eq!(long.apply(Change::Skip, &L, T0), Timer::Idle { done: false });
}

#[test]
fn a_late_end_is_applied_once_and_the_next_phase_starts_now() {
    let w1 = running_pomodoro(T0 + L.work, Phase::Work, 1);
    let late = T0 + L.work + 3 * 3_600_000;
    let (t, e) = w1.due(&L, late);
    assert_eq!(t, running_pomodoro(late + L.short, Phase::ShortBreak, 1));
    assert_eq!(e, Some(End::WorkDone { next: Phase::ShortBreak }));
    let c = running_countdown(T0 + 60_000, 60_000);
    assert_eq!(c.due(&L, T0 + 60_000 + 9_000_000), (Timer::Idle { done: true }, Some(End::Countdown { total: 60_000 })));
    assert_eq!(c.due(&L, T0 + 59_999), (c, None), "before the end");
    let paused = c.apply(Change::Pause, &L, T0 + 10);
    assert_eq!(paused.due(&L, T0 + 99_999_999), (paused, None), "paused never ends");
    let idle = Timer::Idle { done: false };
    assert_eq!(idle.due(&L, T0), (idle, None));
}

#[test]
fn the_time_left_is_clamped_and_each_kind_has_its_word() {
    let c = running_countdown(T0 + 5_000_000, 1_000_000);
    assert_eq!(c.left(T0), Some(1_000_000), "a clock set back never shows more than the total");
    assert_eq!(c.left(T0 + 4_999_000), Some(1_000));
    assert_eq!(c.left(T0 + 9_000_000), Some(0));
    assert_eq!(running_pomodoro(T0 + 3 * MAX_MS, Phase::Work, 1).left(T0), Some(MAX_MS));
    assert_eq!(Timer::Countdown { run: Run::Paused(7), total: 9 }.left(T0), Some(7));
    assert_eq!(Timer::Idle { done: false }.left(T0), None);
    assert!(c.running());
    assert!(!c.apply(Change::Pause, &L, T0).running());
    assert!(!Timer::Idle { done: true }.running());
    let words = [
        (Timer::Idle { done: false }, "idle"),
        (c, "countdown"),
        (running_pomodoro(T0, Phase::Work, 1), "pomodoro"),
        (Timer::Stopwatch { run: Run::Paused(1) }, "stopwatch"),
    ];
    for (t, w) in words {
        assert_eq!(t.word(), w);
    }
    assert_eq!([Phase::Work.word(), Phase::ShortBreak.word(), Phase::LongBreak.word()], ["work", "short", "long"]);
    assert_eq!(L.phase(Phase::ShortBreak), 5 * MINUTE_MS);
}

#[test]
fn next_change_follows_the_chip_or_the_seconds() {
    let e = T0 + 1_500_000;
    let c = running_countdown(e, 1_500_000);
    assert_eq!(c.next_change(T0, false), Some(e - 24 * MINUTE_MS));
    assert_eq!(c.next_change(T0, true), Some(T0 + 1_000));
    assert_eq!(c.next_change(e - 1, false), Some(e));
    assert_eq!(c.next_change(e - 1, true), Some(e));
    assert_eq!(c.next_change(e, false), Some(e));
    assert_eq!(c.next_change(e + 5, true), Some(e + 5));
    // On a boundary the next one is a whole step later.
    assert_eq!(c.next_change(e - 24 * MINUTE_MS, false), Some(e - 23 * MINUTE_MS));
    assert_eq!(c.apply(Change::Pause, &L, T0).next_change(T0, true), None);
    assert_eq!(Timer::Idle { done: true }.next_change(T0, true), None);
    let s = Timer::Stopwatch { run: Run::Running(T0) };
    assert_eq!(s.next_change(T0 + 500, false), Some(T0 + 60_000));
    assert_eq!(s.next_change(T0 + 500, true), Some(T0 + 1_000));
    assert_eq!(s.next_change(T0 + MAX_MS - 10, false), Some(T0 + MAX_MS));
    assert_eq!(s.next_change(T0 + MAX_MS - 10, true), Some(T0 + MAX_MS));
    assert_eq!(s.next_change(T0 + MAX_MS + 1, true), Some(T0 + MAX_MS + 1));
    assert_eq!(running_pomodoro(e, Phase::Work, 1).next_change(T0, false), Some(e - 24 * MINUTE_MS));
}

#[test]
fn a_timer_change_never_touches_the_shutdown() {
    let s = shutdown_in(80);
    let mut t = Timer::Idle { done: false };
    for c in [
        Change::Countdown(60_000),
        Change::Pause,
        Change::Resume,
        Change::Add(60_000),
        Change::Pomodoro,
        Change::Skip,
        Change::Stopwatch,
        Change::Stop,
    ] {
        t = t.apply(c, &L, T0);
        // Whatever the timer is, the saved pair keeps the shutdown and reads back both.
        let text = saved_pair(&t, Some(&s)).expect("saved");
        let (back, kept) = Timer::parse_pair(&text, T0).expect("read back");
        assert_eq!(kept, Some(s), "{c:?}");
        assert_eq!(back, t, "{c:?}");
    }
    // And cancelling the shutdown leaves the timer.
    let running = running_countdown(T0 + 60_000, 60_000);
    let text = saved_pair(&running, None).expect("saved");
    assert_eq!(Timer::parse_pair(&text, T0), Some((running, None)));
}

#[test]
fn pomodoro_lengths_apply_at_the_next_start_and_a_running_one_keeps_its_own() {
    // The control center changes the lengths while a work phase runs on the old ones.
    let running = running_pomodoro(T0 + L.work, Phase::Work, 1);
    let new = Lengths::of(&TimerConfig { work: 50, short_break: 10, long_break: 30, rounds: 2, ..Default::default() });
    assert_eq!(
        running.apply(Change::Pause, &new, T0 + 60_000),
        Timer::Pomodoro { run: Run::Paused(L.work - 60_000), phase: Phase::Work, round: 1 },
        "the phase in progress ends when it was to"
    );
    let (next, _) = running.due(&new, T0 + L.work);
    assert_eq!(next, running_pomodoro(T0 + L.work + new.short, Phase::ShortBreak, 1), "the break that follows has the new length");
    // A phase started now has the new work length, and a long break comes after the new rounds.
    assert_eq!(Timer::Idle { done: false }.apply(Change::Pomodoro, &new, T0), running_pomodoro(T0 + new.work, Phase::Work, 1));
    let (long, _) = running_pomodoro(T0, Phase::Work, 2).due(&new, T0);
    assert_eq!(long, running_pomodoro(T0 + new.long, Phase::LongBreak, 2), "round 2 of 2 is the last");
}
