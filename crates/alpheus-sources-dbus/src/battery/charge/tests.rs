//! Tests of the charge limit's rules (`mod.rs`): when a battery's limit is asked on or off, and what is never
//! sent. No D-Bus and no clock: each test passes the batteries it wants.

use super::*;

const BAT0: &str = "/org/freedesktop/UPower/devices/battery_BAT0";
const BAT1: &str = "/org/freedesktop/UPower/devices/battery_BAT1";

fn lim(batteries: &[(&str, bool)]) -> Limitable {
    Limitable { owner: ":1.7".into(), batteries: batteries.iter().map(|(p, e)| (p.to_string(), *e)).collect() }
}

fn one(on: bool) -> Limitable {
    lim(&[(BAT0, on)])
}

#[test]
fn unset_never_sends_whatever_happens() {
    let mut k = Keeper::new(None);
    assert!(k.owner(Some(":1.7")));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), None);
    assert_eq!(k.asked(false, Some(&one(true)), Some(true)), None);
    assert!(k.owner(Some(":1.8")));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert!(!k.one_shot() && !k.in_flight());
}

#[test]
fn true_at_start_with_the_limit_off_sends_true_once() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
    assert!(k.in_flight());
    k.answered(true);
    assert!(!k.in_flight());
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
}

#[test]
fn true_at_start_with_the_limit_on_sends_nothing() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), None);
    assert!(!k.in_flight());
}

#[test]
fn false_at_start_with_the_limit_on_sends_false() {
    let mut k = Keeper::new(Some(false));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
}

#[test]
fn two_batteries_one_off_is_not_limited() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&lim(&[(BAT0, true), (BAT1, false)])), Some(true)), Some(true));
}

#[test]
fn no_battery_yet_leaves_the_start_rule_armed() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(None, Some(true)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
}

#[test]
fn the_button_then_an_unplug_then_a_second_unplug() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), None);
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    assert!(k.one_shot());
    k.answered(true);
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert!(k.one_shot());
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
    assert!(!k.one_shot());
    k.answered(true);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
}

#[test]
fn pending_on_mains_is_not_an_unplug() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), None);
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert_eq!(k.reading(Some(&one(false)), None), None);
    assert!(k.one_shot());
}

#[test]
fn no_button_on_battery() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(false)), None);
    assert_eq!(k.asked(true, Some(&one(true)), None), None);
    assert!(!k.one_shot());
}

#[test]
fn no_button_without_the_limit_on_or_the_key() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(false)), Some(true)), None);
    assert_eq!(k.asked(true, Some(&lim(&[(BAT0, true), (BAT1, false)])), Some(true)), None);
    assert_eq!(k.asked(true, None, Some(true)), None);
    let mut k = Keeper::new(Some(false));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), None);
}

#[test]
fn keep_the_limit_undoes_at_once() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    assert_eq!(k.asked(false, Some(&one(false)), Some(true)), Some(true));
    assert!(!k.one_shot());
    k.answered(true);
    assert_eq!(k.asked(false, Some(&one(true)), Some(true)), None);
}

#[test]
fn another_tool_turning_the_limit_back_on_ends_the_one_shot() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    // Someone else turned the limit on again: nothing to restore, the flag is stale.
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
    assert!(!k.one_shot());
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
}

#[test]
fn a_refused_full_charge_clears_the_flag_and_is_not_retried() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(false);
    assert!(!k.one_shot() && !k.in_flight());
    assert_eq!(k.reading(Some(&one(true)), Some(true)), None);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
}

#[test]
fn a_refused_start_rule_is_retried_once_off_mains() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
    k.answered(false);
    // The answer's own re-read, even unplugged, never retries: polkit just said no.
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    // On mains, nothing.
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    // The next reading on battery tries once more; refused again, never more.
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
}

#[test]
fn a_refused_restore_is_retried_once_at_the_next_reading_on_battery() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    // Unplugged while asleep: the restore at resume is refused.
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    // A percent later, the session active: the limit comes back.
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
    k.answered(true);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
}

#[test]
fn a_refused_keep_the_limit_is_retried_once_after_the_unplug() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    assert_eq!(k.asked(false, Some(&one(false)), Some(true)), Some(true));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
}

#[test]
fn the_retry_is_spent_until_a_call_goes_through_or_a_new_owner() {
    let mut k = Keeper::new(Some(true));
    k.owner(Some(":1.7"));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    // A new owner: the start rule runs again, and its refusal earns a try of its own.
    assert!(k.owner(Some(":1.8")));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
}

#[test]
fn a_refused_false_is_never_retried() {
    // Only a limit left off is the harm the retry is for; `charge_limit = false` refused stays.
    let mut k = Keeper::new(Some(false));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), Some(false));
    k.answered(false);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
    assert_eq!(k.reading(Some(&one(true)), Some(false)), None);
}

#[test]
fn an_ask_in_flight_is_dropped() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), None);
    assert_eq!(k.asked(false, Some(&one(true)), Some(true)), None);
    assert!(k.one_shot());
    // Readings wait for the answer too.
    assert_eq!(k.reading(Some(&one(false)), Some(false)), None);
    k.answered(true);
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
}

#[test]
fn a_new_owner_drops_the_flag_and_starts_again() {
    let mut k = Keeper::new(Some(true));
    assert!(k.owner(Some(":1.7")));
    assert!(!k.owner(Some(":1.7")));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), None);
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    assert!(k.owner(Some(":1.99")));
    assert!(!k.one_shot());
    assert!(!k.in_flight());
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
}

#[test]
fn upower_gone_is_a_new_owner_too() {
    let mut k = Keeper::new(Some(true));
    k.owner(Some(":1.7"));
    assert_eq!(k.reading(Some(&one(true)), Some(true)), None);
    assert!(k.owner(None));
    assert!(!k.owner(None));
    assert!(k.owner(Some(":1.8")));
    assert_eq!(k.reading(Some(&one(false)), Some(true)), Some(true));
}

#[test]
fn a_restart_with_the_limit_off_sends_true() {
    let mut k = Keeper::new(Some(true));
    assert_eq!(k.reading(Some(&one(false)), Some(false)), Some(true));
}

#[test]
fn the_tap_is_made_only_with_the_key_true_and_the_panel_on() {
    assert!(tap_for(None, true).is_none());
    assert!(tap_for(Some(false), true).is_none());
    assert!(tap_for(Some(true), false).is_none());
    assert!(tap_for(Some(true), true).is_some());
}

#[test]
fn an_ask_in_the_turn_of_a_new_owner_settles_the_start_rule() {
    let mut k = Keeper::new(Some(true));
    assert!(k.owner(Some(":1.7")));
    assert_eq!(k.asked(true, Some(&one(true)), Some(true)), Some(false));
    k.answered(true);
    // The limit is off because of the ask: the start rule must not turn it back on.
    assert_eq!(k.reading(Some(&one(false)), Some(true)), None);
    assert!(k.one_shot());
}
