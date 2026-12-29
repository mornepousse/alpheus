//! Tests of a row's countdown: its start, its seconds, its end and what cancels it.

use crate::power::{
    countdown::Countdown,
    menu::Power,
    power_action::PowerAction,
    power_entry::PowerEntry,
    tests::support::{SECOND, confirm_power_off, counting, digit, row_texts, user, with_rows},
};
use alpheus_bar::launch::confirm::CONFIRM_AFTER;
use alpheus_bar::launch::session::Session;
use alpheus_bar::layout::icons::POWER;
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// With `countdown = 5`, Power off's confirming activation starts the countdown instead of
/// running: a redraw, 5 s left, the question gone, the row drawn as its countdown line in warn.
#[test]
fn the_confirming_activation_starts_the_countdown() {
    let t = Instant::now();
    let mut p = Power::new(&counting(5)).unwrap();
    let (action, at) = confirm_power_off(&mut p, t);
    assert_eq!(action, PowerAction::Redraw, "no RunAndClose");
    let poweroff = PowerEntry::Session(Session::Poweroff);
    assert_eq!(p.counting, Some(Countdown { entry: poweroff, ends: at + 5 * SECOND, left: 5 }));
    assert_eq!(p.question, None);
    let b = p.render();
    assert_eq!(row_texts(&b)[2], format!(" {POWER} Power off in 5 s · Esc"));
    assert_eq!(&b.rows[2].styles()[1..25], "w".repeat(24), "in warn, glyph to Esc");
    assert_eq!(b.cells(), Power::new(&counting(5)).unwrap().render().cells(), "the popup keeps its size");
    // Enter at once, as the same digit: the countdown is not the question, nothing runs.
    assert_eq!(p.key(Key::Enter, false, at + CONFIRM_AFTER), PowerAction::Nothing);
}

/// The deadline is each whole second, then the end; `due` redraws as `left` falls and runs the
/// row at the end, never before.
#[test]
fn the_countdown_steps_each_second_then_runs() {
    let t = Instant::now();
    let mut p = Power::new(&counting(5)).unwrap();
    let (_, at) = confirm_power_off(&mut p, t);
    for n in 1..5u32 {
        assert_eq!(p.deadline(), Some(at + n * SECOND), "the {n}th second");
        assert_eq!(p.due((at + n * SECOND).checked_sub(Duration::from_millis(1)).unwrap()), PowerAction::Nothing, "not yet");
        assert_eq!(p.due(at + n * SECOND), PowerAction::Redraw);
        assert_eq!(p.counting.map(|c| c.left), Some(5 - n as u8));
    }
    assert_eq!(row_texts(&p.render())[2], format!(" {POWER} Power off in 1 s · Esc"));
    assert_eq!(p.deadline(), Some(at + 5 * SECOND), "then its end");
    assert_eq!(p.due((at + 5 * SECOND).checked_sub(Duration::from_millis(1)).unwrap()), PowerAction::Nothing);
    assert_eq!(p.due(at + 5 * SECOND), PowerAction::RunAndClose(PowerEntry::Session(Session::Poweroff)));
    assert_eq!((p.counting, p.deadline()), (None, None), "and nothing left to wait for");
    // A late tick (the loop was busy) still lands on the right second.
    let mut p = Power::new(&counting(5)).unwrap();
    let (_, at) = confirm_power_off(&mut p, t);
    assert_eq!(p.due(at + 2 * SECOND + Duration::from_millis(300)), PowerAction::Redraw);
    assert_eq!(p.counting.map(|c| c.left), Some(3));
    assert_eq!(p.deadline(), Some(at + 3 * SECOND));
    assert_eq!(p.due(at + 9 * SECOND), PowerAction::RunAndClose(PowerEntry::Session(Session::Poweroff)), "very late: runs");
}

/// Escape cancels the countdown and nothing runs, the menu stays (Power off drawn plain); a
/// second Escape closes it.
#[test]
fn esc_cancels_the_countdown_and_runs_nothing() {
    let t = Instant::now();
    let mut p = Power::new(&counting(3)).unwrap();
    let (_, at) = confirm_power_off(&mut p, t);
    assert!(p.counting.is_some());
    assert_eq!(p.key(Key::Escape, false, at + SECOND), PowerAction::Redraw, "cancelled, the menu open");
    assert_eq!((p.counting, p.question, p.deadline()), (None, None, None));
    assert_eq!(row_texts(&p.render())[2], format!(" {POWER} Power off"));
    assert_eq!(p.due(at + 3 * SECOND), PowerAction::Nothing, "its end runs nothing");
    assert_eq!(p.key(Key::Escape, false, at + SECOND), PowerAction::Close, "a second Escape closes");
}

/// Enter and Space, pressed or held, do nothing to a countdown; neither does a held key.
#[test]
fn enter_and_space_during_the_countdown_do_nothing() {
    let t = Instant::now();
    let mut p = Power::new(&counting(3)).unwrap();
    let (_, at) = confirm_power_off(&mut p, t);
    let running = p.counting;
    for (k, repeat) in [(Key::Enter, false), (Key::Char(' '), false), (Key::Enter, true), (Key::Char('3'), true), (Key::Escape, true)] {
        assert_eq!(p.key(k, repeat, at + SECOND), PowerAction::Nothing, "{k:?} repeat {repeat}");
        assert_eq!(p.counting, running, "{k:?} repeat {repeat}");
    }
    assert_eq!(p.hover(2), PowerAction::Nothing, "hovering its own row keeps it");
    assert_eq!(p.press(2, at + SECOND), PowerAction::Nothing, "so does a press on it");
    assert_eq!(p.counting, running);
}

/// Any other key cancels it, and only cancels (the key does nothing else); so do a hover and a
/// press on another row, the hover selecting that row, the press running nothing.
#[test]
fn any_other_key_or_a_hover_elsewhere_cancels_it() {
    let t = Instant::now();
    let start = || {
        let mut p = Power::new(&counting(3)).unwrap();
        let (_, at) = confirm_power_off(&mut p, t);
        (p, at + SECOND)
    };
    for k in [Key::Up, Key::Down, Key::Tab, Key::Char('x'), Key::Char('1'), Key::Char('3'), Key::Left] {
        let (mut p, now) = start();
        assert_eq!(p.key(k, false, now), PowerAction::Redraw, "{k:?}");
        assert_eq!((p.counting, p.question, p.selected), (None, None, Some(2)), "{k:?}: cancelled, nothing else");
    }
    let (mut p, _) = start();
    assert_eq!(p.hover(0), PowerAction::Redraw);
    assert_eq!((p.counting, p.selected), (None, Some(0)), "a hover elsewhere: cancelled, that row selected");
    let (mut p, now) = start();
    assert_eq!(p.press(0, now), PowerAction::Redraw, "a press elsewhere cancels and never runs Lock");
    assert_eq!((p.counting, p.selected), (None, Some(0)));
    assert_eq!(p.hover(9), PowerAction::Nothing, "past the rows: nothing");
}

/// A row's own countdown overrides the global one, and counts for a row that does not ask
/// (at its first activation); a confirm row without its own takes the global one.
#[test]
fn a_rows_own_countdown_overrides_the_global_one() {
    let t = Instant::now();
    let mut own = user("Own", false);
    own.countdown = Some(2);
    let mut asks = user("Asks", true);
    asks.countdown = Some(7);
    let mut c = with_rows(vec![own, asks, user("Global", true)]);
    c.power.countdown = 4;
    let mut p = Power::new(&c).unwrap();
    assert_eq!(digit(&mut p, '4', t), PowerAction::Redraw, "no question: its countdown at once");
    assert_eq!(p.counting, Some(Countdown { entry: PowerEntry::User(0), ends: t + 2 * SECOND, left: 2 }));
    let mut p = Power::new(&c).unwrap();
    digit(&mut p, '5', t);
    assert_eq!(digit(&mut p, '5', t + CONFIRM_AFTER), PowerAction::Redraw);
    assert_eq!(p.counting.map(|c| (c.entry, c.left)), Some((PowerEntry::User(1), 7)), "its own 7 over the global 4");
    let mut p = Power::new(&c).unwrap();
    digit(&mut p, '6', t);
    digit(&mut p, '6', t + CONFIRM_AFTER);
    assert_eq!(p.counting.map(|c| (c.entry, c.left)), Some((PowerEntry::User(2), 4)), "the global one");
    // A row's own 0 turns the global one off for it.
    let mut zero = user("Zero", true);
    zero.countdown = Some(0);
    let mut c = with_rows(vec![zero]);
    c.power.countdown = 4;
    let mut p = Power::new(&c).unwrap();
    digit(&mut p, '4', t);
    assert_eq!(digit(&mut p, '4', t + CONFIRM_AFTER), PowerAction::RunAndClose(PowerEntry::User(0)));
}

/// `countdown = 0` (the default): the confirming activation runs at once.
#[test]
fn countdown_zero_runs_at_once() {
    let t = Instant::now();
    let mut p = Power::new(&counting(0)).unwrap();
    let (action, _) = confirm_power_off(&mut p, t);
    assert_eq!(action, PowerAction::RunAndClose(PowerEntry::Session(Session::Poweroff)));
    assert_eq!((p.counting, p.deadline()), (None, None));
    // Lock does not ask and has no countdown of its own: the global one leaves it alone.
    let mut p = Power::new(&counting(5)).unwrap();
    assert_eq!(digit(&mut p, '1', t), PowerAction::RunAndClose(PowerEntry::Session(Session::Lock)));
}
