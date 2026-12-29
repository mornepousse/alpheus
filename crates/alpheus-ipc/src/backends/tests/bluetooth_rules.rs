//! Tests of the rules both sides apply to Bluetooth: the power plan, the unblock wait, the keys.

use crate::backends::bluetooth::rules::*;
use crate::backends::bluetooth::unblock::*;

#[test]
fn connected_first_then_by_name_in_any_case() {
    let mut v = [(false, "alpha"), (true, "Zulu"), (false, "Bravo"), (true, "mike")];
    v.sort_by_cached_key(|(c, n)| paired_key(*c, n));
    assert_eq!(v.map(|(_, n)| n), ["mike", "Zulu", "alpha", "Bravo"]);
}

#[test]
fn equal_names_tie_so_a_stable_sort_keeps_the_reader_order() {
    assert_eq!(paired_key(false, "Buds"), paired_key(false, "buds"));
    assert_ne!(paired_key(true, "buds"), paired_key(false, "buds"));
}

#[test]
fn only_off_blocked_is_blocked() {
    assert!(adapter_blocked("off-blocked"));
    for other in ["on", "off", "off-enabling", "on-disabling", ""] {
        assert!(!adapter_blocked(other), "{other}");
    }
}

#[test]
fn powering_on_a_blocked_adapter_unblocks_first() {
    assert_eq!(power_plan(true, true), PowerPlan::UnblockThenOn);
    assert_eq!(power_plan(true, false), PowerPlan::Set(true));
    assert_eq!(power_plan(false, false), PowerPlan::Set(false));
    assert_eq!(power_plan(false, true), PowerPlan::UnblockThenOn, "a blocked row is unblocked, powered or not");
}

#[test]
fn an_already_connected_failure_is_done() {
    assert!(connect_already_done("Failed to connect: org.bluez.Error.AlreadyConnected\n"));
    assert!(connect_already_done("org.bluez.Error.AlreadyConnected"));
    assert!(!connect_already_done("Failed to connect: org.bluez.Error.Failed"));
    assert!(!connect_already_done(""));
}

#[test]
fn a_pairing_connects_unless_it_already_did() {
    assert!(connect_after_pairing(false));
    assert!(!connect_after_pairing(true));
}

#[test]
fn the_wait_ends_at_the_unblock_or_at_the_bound() {
    assert_eq!(unblock_wait(1, false), UnblockWait::PowerOn);
    assert_eq!(unblock_wait(1, true), UnblockWait::Reread);
    assert_eq!(unblock_wait(UNBLOCK_READS - 1, true), UnblockWait::Reread);
    assert_eq!(unblock_wait(UNBLOCK_READS, true), UnblockWait::PowerOn, "spent: power on once anyway");
    assert!(UNBLOCK_STEP * (UNBLOCK_READS as u32) <= std::time::Duration::from_millis(500));
}
