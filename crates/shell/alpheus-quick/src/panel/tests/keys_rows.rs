//! Tests of the keys on two rows of the quick panel: the Power profile row's both-way steps, and Space on the session row.

use super::quick::*;
use crate::layout::draw::rows;
use crate::layout::row::Row;
use crate::panel::focus::Focus;
use crate::panel::quick::*;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::launch::session::Session;
use alpheus_common::exec::argv::Argv;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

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
    assert!(text.ends_with("‹ Balanced ›"), "{text:?}");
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
        QuickAction::RunAndClose { argv: Argv::fixed(&["systemctl", "reboot"]), what: "reboot".into() },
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
        QuickAction::RunAndClose { argv: Argv::fixed(&["alpheus-lock"]), what: "lock".into() }
    );
}

#[test]
fn quick_hover_selects_the_row() {
    let w = World::full();
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    // Lines: volume, brightness, separator, mic, DND, profile, separator, session.
    assert_eq!(q.hover(&l, (10, 4)), QuickAction::Redraw);
    assert_eq!(q.selected, Row::Dnd);
    assert_eq!(q.hover(&l, (12, 4)), QuickAction::Nothing, "the same row: no redraw");
    assert_eq!(q.hover(&l, (10, 2)), QuickAction::Nothing, "a separator selects nothing");
    assert_eq!(q.hover(&l, (10, 30)), QuickAction::Nothing, "below the lines");
    assert_eq!(q.selected, Row::Dnd);
    assert!(!q.dnd.open && q.confirm.is_none(), "hovering opens and runs nothing");
}

#[test]
fn quick_hover_elsewhere_cancels_the_session_question() {
    let w = World::full();
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    q.selected = Row::Session;
    q.button = Session::Reboot;
    let t = Instant::now();
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Redraw);
    assert!(q.confirm.is_some());
    assert_eq!(q.hover(&l, (10, 3)), QuickAction::Redraw);
    assert_eq!((q.selected, q.confirm.is_none()), (Row::Mic, true), "moving away cancels the question, as an arrow does");
}

#[test]
fn lists_never_wrap() {
    let w = World::full();
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    q.selected = Row::Session;
    let t = Instant::now();
    assert_eq!(q.key(&l, Key::Down, false, t), QuickAction::Nothing, "↓ on the last row stays");
    assert_eq!(q.selected, Row::Session);
    q.selected = Row::Volume;
    assert_eq!(q.key(&l, Key::Up, false, t), QuickAction::Nothing, "↑ on the first row stays");
    assert_eq!(q.selected, Row::Volume);
}
