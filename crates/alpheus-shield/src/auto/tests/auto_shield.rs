//! Tests of the automatic Shield.

use crate::auto::auto_shield::AutoShield;
use alpheus_sources::network::uplink::Uplink;

const UNTRUSTED: Uplink = Uplink::Wifi { id: 7, trusted: false };

const TRUSTED: Uplink = Uplink::Wifi { id: 8, trusted: true };

const CABLE: Uplink = Uplink::Ethernet { id: 9 };

/// An untrusted Wi-Fi with Shield off: alpheus orders it on, and the flag then appears.
fn ours() -> AutoShield {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), Some(true));
    a.edge(true);
    a
}

#[test]
fn untrusted_turns_on_once() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), Some(true));
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), None, "the same connection is not asked twice, the flag not up yet");
    a.edge(true);
    assert_eq!(a.uplink(UNTRUSTED, Some(true)), None, "already on: nothing to do");
}

#[test]
fn trusted_turns_off_only_ours() {
    let mut a = ours();
    assert_eq!(a.uplink(TRUSTED, Some(true)), Some(false));
    assert_eq!(a.uplink(TRUSTED, Some(true)), None, "once: it is no longer ours");
    let mut a = ours();
    assert_eq!(a.uplink(CABLE, Some(true)), Some(false), "a cable counts as trusted");
}

#[test]
fn on_by_hand_is_never_turned_off() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(true)), None, "already on: not ours");
    assert_eq!(a.uplink(TRUSTED, Some(true)), None);
    let mut a = AutoShield::new();
    a.edge(true);
    assert_eq!(a.uplink(CABLE, Some(true)), None, "an edge nobody here ordered is the user's");
}

#[test]
fn off_by_hand_is_not_redone_on_that_connection() {
    let mut a = ours();
    a.edge(false);
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), None);
    assert_eq!(a.shield_state(Some(false)), None, "nor when Shield's state is read again");
}

#[test]
fn off_by_hand_when_it_was_on_by_hand_is_not_redone_either() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(true)), None);
    a.edge(false);
    assert_eq!(a.shield_state(Some(false)), None, "the user undid it on this connection");
}

#[test]
fn a_new_connection_is_judged_afresh() {
    let mut a = ours();
    a.edge(false);
    assert_eq!(a.uplink(Uplink::Wifi { id: 11, trusted: false }, Some(false)), Some(true));
}

#[test]
fn a_failed_or_cancelled_switch_is_not_retried_on_that_connection() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), Some(true));
    a.refused();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), None, "the prompt was cancelled: not again here");
    assert_eq!(a.shield_state(Some(false)), None);
    assert_eq!(a.uplink(Uplink::Wifi { id: 12, trusted: false }, Some(false)), Some(true), "a new connection, a new try");
}

#[test]
fn a_refused_switch_leaves_nothing_ours() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), Some(true));
    a.refused();
    a.edge(true);
    assert_eq!(a.uplink(CABLE, Some(true)), None, "the flag that came after the refusal is the user's");
}

#[test]
fn ours_only_after_the_flag() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), Some(true));
    assert_eq!(a.uplink(CABLE, Some(false)), None, "ordered, the flag not up: nothing to take back");
    a.edge(true);
    assert_eq!(a.shield_state(Some(true)), Some(false), "the flag came while on a cable: now ours, and judged");
}

#[test]
fn offline_and_vpn_change_nothing() {
    let mut a = ours();
    assert_eq!(a.uplink(Uplink::Offline, Some(true)), None);
    assert_eq!(a.shield_state(Some(true)), None, "the last uplink is kept: still the untrusted Wi-Fi");
    assert_eq!(a.uplink(TRUSTED, Some(true)), Some(false), "ours survived the dropout");
}

#[test]
fn unknown_state_waits_then_judges() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, None), None);
    assert_eq!(a.shield_state(None), None);
    assert_eq!(a.shield_state(Some(false)), Some(true));
    assert_eq!(a.shield_state(Some(false)), None, "once");
    let mut a = AutoShield::new();
    assert_eq!(a.shield_state(Some(false)), None, "no uplink yet");
}

#[test]
fn a_busy_switch_is_judged_again() {
    // The off order met another command holding the slot: ours again, and the next judgement gives it.
    let mut a = ours();
    assert_eq!(a.uplink(CABLE, Some(true)), Some(false));
    a.busy();
    assert_eq!(a.shield_state(Some(true)), Some(false));
    // The on order, the same: the connection is not marked tried.
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(UNTRUSTED, Some(false)), Some(true));
    a.busy();
    assert_eq!(a.shield_state(Some(false)), Some(true));
    a.busy();
    a.busy();
    assert_eq!(a.shield_state(Some(false)), Some(true), "a second `busy` takes nothing more back");
}

#[test]
fn a_new_connection_while_the_prompt_is_open_keeps_the_first_order() {
    let mut a = AutoShield::new();
    assert_eq!(a.uplink(Uplink::Wifi { id: 7, trusted: false }, Some(false)), Some(true));
    // The pkexec prompt for id 7 is open: a second `on` would meet a held slot.
    assert_eq!(a.uplink(Uplink::Wifi { id: 8, trusted: false }, Some(false)), None, "no second order while one waits");
    a.edge(true);
    assert_eq!(a.uplink(CABLE, Some(true)), Some(false), "the flag followed the first order: ours");
}
