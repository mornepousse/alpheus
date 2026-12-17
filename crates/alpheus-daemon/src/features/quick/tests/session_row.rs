//! Tests of the session row inside the quick panel: `[power] builtins = false` hides its four
//! buttons, as it hides the four fixed rows of the ⏻ menu.

use super::*;

/// The rows the panel shows for `w`, and its drawn session buttons.
fn session_of(w: &World) -> (Vec<Row>, Vec<Session>) {
    let l = w.live();
    let q = panel_opened_on(w, Focus::Top);
    (shown(&l, &q), q.buttons(&l))
}

#[test]
fn builtins_false_hides_the_session_buttons() {
    let mut w = World::full();
    w.builtins = false;
    let (rows, buttons) = session_of(&w);
    assert!(!rows.contains(&Row::Session), "no session row: {rows:?}");
    assert!(buttons.is_empty(), "no session button: {buttons:?}");
    // No row is selectable: walking down from the top never lands on it.
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    let t = Instant::now();
    for _ in 0..rows.len() + 2 {
        q.key(&l, Key::Down, false, t);
        assert_ne!(q.selected, Row::Session);
    }
}

#[test]
fn builtins_true_keeps_them() {
    let w = World::full();
    assert!(w.builtins, "the default");
    let (rows, buttons) = session_of(&w);
    assert!(rows.contains(&Row::Session));
    assert_eq!(buttons, [Session::Lock, Session::Reboot, Session::Poweroff]);
}

/// The panel's session row selected on Reboot, its question asked at `t`.
fn counting_panel(w: &World, t: Instant) -> Quick {
    let mut q = panel_opened_on(w, Focus::Top);
    q.selected = Row::Session;
    q.button = Session::Reboot;
    assert_eq!(q.key(&w.live(), Key::Enter, false, t), QuickAction::Redraw, "the question");
    q
}

#[test]
fn countdown_runs_after_the_confirming_press_in_the_panel() {
    let mut w = World::full();
    w.countdown = 3;
    let l = w.live();
    let t = Instant::now();
    let mut q = counting_panel(&w, t);
    let on = t + Duration::from_secs(1);
    assert_eq!(q.key(&l, Key::Enter, false, on), QuickAction::Redraw, "the confirming press starts the countdown, nothing runs");
    assert_eq!(q.confirm, None);
    assert_eq!(row_texts(&rows(&l, &q))[7], format!(" {REBOOT} Reboot in 3 s · Esc"));
    assert_eq!(rows(&l, &q).rows[7].styles()[1..12], "w".repeat(11), "in warn");
    assert_eq!(q.deadline(), Some(on + Duration::from_secs(1)), "the timer waits for the next whole second");
    let d = q.due(on + Duration::from_secs(1));
    assert_eq!((d.redraw, d.run.len()), (true, 0), "one second on: 2 s, still waiting");
    assert_eq!(row_texts(&rows(&l, &q))[7], format!(" {REBOOT} Reboot in 2 s · Esc"));
    let d = q.due(on + Duration::from_secs(3));
    assert_eq!(d.run, [QuickAction::RunAndClose { argv: argv(&["systemctl", "reboot"]), what: "reboot".into() }], "at 0 it runs");
    assert_eq!((q.deadline(), q.ticking), (None, None), "and the timer rests");
}

#[test]
fn a_key_or_a_press_cancels_the_countdown_and_runs_nothing() {
    let mut w = World::full();
    w.countdown = 3;
    let l = w.live();
    let t = Instant::now();
    let on = t + Duration::from_secs(1);
    for key in [Key::Escape, Key::Down, Key::Enter, Key::Char('x')] {
        let mut q = counting_panel(&w, t);
        q.key(&l, Key::Enter, false, on);
        assert_eq!(q.key(&l, key, false, on), QuickAction::Redraw, "{key:?} cancels");
        assert_eq!(q.ticking, None);
        assert!(q.due(on + Duration::from_secs(9)).run.is_empty(), "{key:?}: nothing runs");
    }
    let mut q = counting_panel(&w, t);
    q.key(&l, Key::Enter, false, on);
    assert_eq!(q.press(&l, (20, SESSION_LINE), Button::Left, on), QuickAction::Redraw, "a press cancels");
    assert_eq!(q.ticking, None);
}

#[test]
fn countdown_zero_and_unasked_sessions_keep_their_behaviour() {
    let mut w = World::full();
    w.countdown = 3;
    let mut q = panel_opened_on(&w, Focus::Top);
    q.selected = Row::Session;
    let lock = QuickAction::RunAndClose { argv: argv(&["loginctl", "lock-session"]), what: "lock".into() };
    assert_eq!(q.key(&w.live(), Key::Enter, false, Instant::now()), lock, "lock never counts");
    w.countdown = 0;
    let t = Instant::now();
    let mut q = counting_panel(&w, t);
    assert!(matches!(q.key(&w.live(), Key::Enter, false, t + Duration::from_secs(1)), QuickAction::RunAndClose { .. }), "0: at once");
}
