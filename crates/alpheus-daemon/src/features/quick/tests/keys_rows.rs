//! Tests of the keys on two rows of the quick panel: the Power profile row's both-way steps, and Space on the session row.

use super::*;

/// The panel open on the Power profile row, the daemon offering all three profiles with `active` on.
fn profile_panel(active: Profile) -> (World, Quick) {
    let mut w = World::full();
    w.profile = ProfileState { active: Some(active), offered: Profile::ALL.to_vec() };
    let mut q = panel_opened_on(&w, Focus::Top);
    q.selected = Row::Profile;
    (w, q)
}

fn set_profile(name: &str) -> QuickAction {
    run(&["powerprofilesctl", "set", name], &format!("profile {name}"))
}

#[test]
fn power_profile_row_draws_both_arrows() {
    let (w, q) = profile_panel(Profile::Balanced);
    let text = row_texts(&rows(&w.live(), &q))[5].clone();
    assert!(text.ends_with("‹ balanced ›"), "{text:?}");
    assert_eq!(text.matches('›').count(), 1);
    assert_eq!(text.matches('‹').count(), 1, "no lone ›");
}

#[test]
fn right_steps_forward_and_left_steps_back() {
    let (w, mut q) = profile_panel(Profile::Balanced);
    let (l, t) = (w.live(), Instant::now());
    assert_eq!(q.key(&l, Key::Right, false, t), set_profile("performance"));
    assert_eq!(q.key(&l, Key::Left, false, t), set_profile("power-saver"));
    let (w, mut q) = profile_panel(Profile::PowerSaver);
    assert_eq!(q.key(&w.live(), Key::Left, false, t), set_profile("performance"), "back wraps as forward does");
}

#[test]
fn space_steps_the_profile() {
    let (w, mut q) = profile_panel(Profile::Balanced);
    assert_eq!(q.key(&w.live(), Key::Char(' '), false, Instant::now()), set_profile("performance"));
    assert_eq!(q.key(&w.live(), Key::Enter, false, Instant::now()), set_profile("performance"));
}

#[test]
fn a_held_arrow_on_the_profile_row_sends_one_command() {
    let (w, mut q) = profile_panel(Profile::Balanced);
    assert_eq!(q.key(&w.live(), Key::Right, true, Instant::now()), QuickAction::Nothing);
}

#[test]
fn space_activates_the_session_button() {
    let w = World::full();
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    q.selected = Row::Session;
    q.button = Session::Reboot;
    let t = Instant::now();
    assert_eq!(q.key(&l, Key::Char(' '), false, t), QuickAction::Redraw, "the first Space asks");
    assert!(row_texts(&rows(&l, &q))[7].contains("Reboot? ⏎"));
    assert_eq!(
        q.key(&l, Key::Char(' '), false, t + Duration::from_millis(500)),
        QuickAction::RunAndClose { argv: argv(&["systemctl", "reboot"]), what: "reboot".into() },
        "the second within the window runs it"
    );
}

#[test]
fn space_on_lock_locks_at_once() {
    let w = World::full();
    let mut q = panel_opened_on(&w, Focus::Top);
    q.selected = Row::Session;
    q.button = Session::Lock;
    assert_eq!(
        q.key(&w.live(), Key::Char(' '), false, Instant::now()),
        QuickAction::RunAndClose { argv: argv(&["loginctl", "lock-session"]), what: "lock".into() }
    );
}
