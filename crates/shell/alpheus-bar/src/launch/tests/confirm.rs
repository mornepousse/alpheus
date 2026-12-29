use super::super::confirm::*;
use super::super::session::Session;
use std::time::Duration;
use std::time::Instant;

const MS: Duration = Duration::from_millis(1);

#[test]
fn lock_and_log_out_run_at_once_and_clear_another_question() {
    let t = Instant::now();
    let mut q = Some((Session::Reboot, t + CONFIRM));
    assert_eq!(activate(&mut q, Session::Lock, t), ConfirmStep::Run);
    assert_eq!(q, None, "another entry: the question goes");
    assert_eq!(activate(&mut q, Session::Logout, t), ConfirmStep::Run);
    assert_eq!(q, None, "never a question of their own");
}

/// The rule of "Reboot and power off ask first, and a second activation confirms from 0.4 s to 3 s" (docs/decisions.md): the second
/// activation counts from 0.4 s after the question, until 3 s.
#[test]
fn reboot_and_power_off_ask_then_confirm_from_0_4_s_until_3_s() {
    for s in [Session::Reboot, Session::Poweroff] {
        let t = Instant::now();
        let mut q = None;
        assert_eq!(activate(&mut q, s, t), ConfirmStep::Ask, "{s:?}: the first activation asks");
        assert_eq!(q, Some((s, t + CONFIRM)));
        assert_eq!(activate(&mut q, s, t + 100 * MS), ConfirmStep::Wait, "a double click never confirms");
        assert_eq!(activate(&mut q, s, (t + CONFIRM_AFTER).checked_sub(MS).unwrap()), ConfirmStep::Wait, "just inside 0.4 s");
        assert_eq!(q, Some((s, t + CONFIRM)), "waiting leaves the question and its 3 s as they were");
        assert_eq!(activate(&mut q, s, t + CONFIRM_AFTER), ConfirmStep::Run, "0.4 s on: it counts");
        assert_eq!(q, None, "answered");
        activate(&mut q, s, t);
        assert_eq!(activate(&mut q, s, (t + CONFIRM).checked_sub(MS).unwrap()), ConfirmStep::Run, "just inside 3 s");
        activate(&mut q, s, t);
        assert_eq!(activate(&mut q, s, t + CONFIRM), ConfirmStep::Ask, "3 s on: expired, it asks again");
        assert_eq!(q, Some((s, t + CONFIRM + CONFIRM)));
    }
}

#[test]
fn another_entry_asks_its_own_question() {
    let t = Instant::now();
    let mut q = None;
    assert_eq!(activate(&mut q, Session::Reboot, t), ConfirmStep::Ask);
    let later = t + Duration::from_secs(1);
    assert_eq!(activate(&mut q, Session::Poweroff, later), ConfirmStep::Ask, "reboot's question never confirms power off");
    assert_eq!(q, Some((Session::Poweroff, later + CONFIRM)));
}

/// The generic question (the quick panel's session buttons and its Bluetooth forget): `activate`
/// for an entry that asks, on any question type.
#[test]
fn ask_is_activate_for_a_question_that_asks() {
    let t = Instant::now();
    let mut q: Option<(&str, Instant)> = None;
    assert_eq!(ask(&mut q, "a", t), ConfirmStep::Ask);
    assert_eq!(q, Some(("a", t + CONFIRM)));
    assert_eq!(ask(&mut q, "a", (t + CONFIRM_AFTER).checked_sub(MS).unwrap()), ConfirmStep::Wait, "too soon");
    assert_eq!(ask(&mut q, "b", t + MS), ConfirmStep::Ask, "another question asks its own");
    assert_eq!(q, Some(("b", t + MS + CONFIRM)));
    assert_eq!(ask(&mut q, "b", t + MS + CONFIRM_AFTER), ConfirmStep::Run);
    assert_eq!(q, None, "answered");
    for s in [Session::Reboot, Session::Poweroff] {
        let (mut by_activate, mut by_ask) = (None, None);
        for ms in [0, 100, 400, 2999, 3000] {
            let at = t + ms * MS;
            assert_eq!(activate(&mut by_activate, s, at), ask(&mut by_ask, s, at), "{s:?} at {ms} ms");
            assert_eq!(by_activate, by_ask, "{s:?} at {ms} ms");
        }
    }
}

#[test]
fn the_question_expires_at_3_s() {
    let t = Instant::now();
    let mut q = Some((Session::Reboot, t + CONFIRM));
    assert!(!expire(&mut q, (t + CONFIRM).checked_sub(MS).unwrap()));
    assert_eq!(q, Some((Session::Reboot, t + CONFIRM)), "still asking");
    assert!(expire(&mut q, t + CONFIRM), "3 s: gone, redrawn");
    assert_eq!(q, None);
    assert!(!expire(&mut q, t + CONFIRM), "nothing left to expire");
}
