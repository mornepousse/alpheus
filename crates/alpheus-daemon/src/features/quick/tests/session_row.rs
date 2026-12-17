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
