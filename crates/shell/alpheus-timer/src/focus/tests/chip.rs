//! Tests of the timer's chip (`chip.rs`): its glyph, text and look, alone and behind a shutdown's.

use super::support::{T0, running_countdown, running_pomodoro, shutdown_in};
use crate::focus::chip::chip_with_shutdown;
use crate::focus::phase::Phase;
use crate::focus::run::Run;
use crate::focus::timer::{MINUTE_MS, Timer};
use alpheus_bar::layout::icons::{BREAK, STOPWATCH, WORK};
use alpheus_bar::layout::segments::glyphs::PAUSE;
use alpheus_config::panels::timer_idle::TimerIdle;
use alpheus_vocab::timer::chip_look::ChipLook;
use alpheus_vocab::timer::timer_chip::{DONE, TIMER, TimerChip};

/// What the chip shows at `now` (idle chip as a glyph): its glyph, text and look.
fn chip_parts(t: Timer, now: u64) -> Option<(char, Option<&'static str>, ChipLook)> {
    // The text is leaked into a static to keep the table below short.
    t.chip(now, TimerIdle::Glyph).map(|c| (c.glyph, c.text.map(|s| &*Box::leak(s.into_boxed_str())), c.look))
}

#[test]
fn the_chip_reads_minutes() {
    let left = |ms: u64| running_countdown(T0 + ms, 4_000_000);
    assert_eq!(chip_parts(left(1_500_000), T0), Some((TIMER, Some("25m"), ChipLook::Running)));
    assert_eq!(chip_parts(left(1_440_001), T0), Some((TIMER, Some("25m"), ChipLook::Running)));
    assert_eq!(chip_parts(left(1_440_000), T0), Some((TIMER, Some("24m"), ChipLook::Running)));
    assert_eq!(chip_parts(left(1), T0), Some((TIMER, Some("1m"), ChipLook::Running)));
    assert_eq!(chip_parts(left(3_900_000), T0), Some((TIMER, Some("1h05"), ChipLook::Running)));
    assert_eq!(chip_parts(running_pomodoro(T0 + 900_000, Phase::ShortBreak, 1), T0), Some((BREAK, Some("15m"), ChipLook::Running)));
    assert_eq!(chip_parts(running_pomodoro(T0 + 900_000, Phase::LongBreak, 4), T0), Some((BREAK, Some("15m"), ChipLook::Running)));
    assert_eq!(chip_parts(running_pomodoro(T0 + 900_000, Phase::Work, 1), T0), Some((WORK, Some("15m"), ChipLook::Running)));
    let sw = Timer::Stopwatch { run: Run::Running(T0) };
    assert_eq!(chip_parts(sw, T0 + 59_999), Some((STOPWATCH, Some("0m"), ChipLook::Running)));
    assert_eq!(chip_parts(sw, T0 + 720_000), Some((STOPWATCH, Some("12m"), ChipLook::Running)));
    let p = Timer::Countdown { run: Run::Paused(1_440_000), total: 1_500_000 };
    assert_eq!(chip_parts(p, T0), Some((PAUSE, Some("24m"), ChipLook::Paused)));
    let ps = Timer::Stopwatch { run: Run::Paused(720_000) };
    assert_eq!(chip_parts(ps, T0), Some((PAUSE, Some("12m"), ChipLook::Paused)));
    let idle = Timer::Idle { done: false };
    assert_eq!(idle.chip(T0, TimerIdle::Glyph), Some(TimerChip { glyph: TIMER, text: None, look: ChipLook::Idle }));
    assert_eq!(idle.chip(T0, TimerIdle::Hidden), None);
    let done = TimerChip { glyph: DONE, text: Some("done".into()), look: ChipLook::Done };
    for i in [TimerIdle::Glyph, TimerIdle::Hidden] {
        assert_eq!(Timer::Idle { done: true }.chip(T0, i), Some(done.clone()));
    }
    // Hidden only hides the idle chip.
    assert!(left(60_000).chip(T0, TimerIdle::Hidden).is_some());
}

#[test]
fn the_chip_shows_the_shutdown_before_the_timer() {
    let s = shutdown_in(80);
    let c = running_countdown(T0 + 25 * MINUTE_MS, 30 * MINUTE_MS).chip(T0, TimerIdle::Glyph);
    let both = chip_with_shutdown(c, Some(&s), T0).expect("a chip");
    assert_eq!(format!("{} {}", both.glyph, both.text.as_deref().unwrap_or("")), format!("\u{23fb} 1h20 \u{b7} {TIMER} 25m"));
    assert_eq!(both.look, ChipLook::Running);
    // An idle timer adds nothing: the shutdown alone.
    let idle = Timer::Idle { done: false }.chip(T0, TimerIdle::Glyph);
    let alone = chip_with_shutdown(idle, Some(&s), T0).expect("a chip");
    assert_eq!((alone.glyph, alone.text.as_deref()), ('\u{23fb}', Some("1h20")));
    // Even a hidden idle chip shows a pending shutdown.
    assert!(chip_with_shutdown(None, Some(&s), T0).is_some());
    // A paused timer keeps its pause glyph in the second part.
    let p = Timer::Countdown { run: Run::Paused(60_000), total: 120_000 }.chip(T0, TimerIdle::Glyph);
    assert_eq!(chip_with_shutdown(p, Some(&s), T0).and_then(|c| c.text).as_deref(), Some(&*format!("1h20 \u{b7} {PAUSE} 1m")));
    // No shutdown: the timer's chip as it was.
    let c = running_countdown(T0 + 25 * MINUTE_MS, 30 * MINUTE_MS).chip(T0, TimerIdle::Glyph);
    assert_eq!(chip_with_shutdown(c.clone(), None, T0), c);
    // The warn colour only in the last minute.
    let late = chip_with_shutdown(None, Some(&s), s.end - 30_000).expect("a chip");
    assert_eq!(late.look, ChipLook::Warn);
    let early = chip_with_shutdown(None, Some(&s), s.end - 61_000).expect("a chip");
    assert_eq!(early.look, ChipLook::Running);
}
