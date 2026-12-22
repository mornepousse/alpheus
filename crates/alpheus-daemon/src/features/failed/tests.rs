//! Tests of the failed-units model (`mod.rs`): the total of the two counts, when the notice goes
//! and what it says. No bus, no clock, no daemon.

use super::*;
use alpheus_bar::state::failed_total as total;
use alpheus_config::config::{BarConfig, FailedConfig};

/// The two managers' counts, each possibly unknown.
fn counts(system: Option<u32>, user: Option<u32>) -> Failed {
    Failed { system, user }
}

#[test]
fn the_total_adds_the_known_counts() {
    assert_eq!(total(&counts(Some(2), Some(1))), Some(3));
    assert_eq!(total(&counts(Some(2), None)), Some(2), "a user manager that is not there: the system count alone");
    assert_eq!(total(&counts(None, Some(1))), Some(1));
    assert_eq!(total(&counts(Some(0), Some(0))), Some(0));
    assert_eq!(total(&counts(None, None)), None, "neither known: no state");
    assert_eq!(total(&counts(Some(u32::MAX), Some(1))), Some(u32::MAX), "saturates");
}

/// A notice that has heard both managers (what the daemon does once each answered).
fn settled() -> Notice {
    let mut n = Notice::default();
    n.settle_system();
    n.settle_user();
    n
}

#[test]
fn a_notice_waits_until_both_managers_answered_once() {
    let mut n = Notice::default();
    assert_eq!(n.feed(Some(1), true), None, "neither answered: the first notice would carry half the total");
    n.settle_system();
    assert_eq!(n.feed(Some(1), true), None, "the user manager has not answered");
    n.settle_user();
    assert_eq!(n.feed(Some(2), true), Some(2), "one notice, the whole total");
    assert_eq!(n.feed(Some(2), true), None);
}

#[test]
fn a_notice_offered_again_after_settling_carries_the_total() {
    let mut n = Notice::default();
    n.settle_system();
    assert_eq!(n.feed(Some(1), true), None);
    n.settle_user();
    assert_eq!(n.feed(n.last(), true), Some(1), "the latest total seen while unsettled is kept");
}

#[test]
fn a_notice_goes_on_a_rise_and_is_rearmed_at_zero() {
    let mut n = settled();
    assert_eq!(n.feed(Some(0), true), None);
    assert_eq!(n.feed(Some(2), true), Some(2));
    assert_eq!(n.feed(Some(2), true), None, "the same total: once");
    assert_eq!(n.feed(Some(1), true), None, "a fall is no notice");
    assert_eq!(n.feed(Some(2), true), None, "a rise back to what was notified is not above it");
    assert_eq!(n.feed(Some(3), true), Some(3));
    assert_eq!(n.feed(Some(0), true), None);
    assert_eq!(n.feed(Some(1), true), Some(1), "re-armed at zero");
}

#[test]
fn a_notice_waits_for_the_server() {
    let mut n = settled();
    assert_eq!(n.feed(Some(2), false), None, "nobody to show it: still armed");
    assert_eq!(n.last(), Some(2));
    assert_eq!(n.feed(n.last(), true), Some(2), "offered again when the server starts");
    assert_eq!(n.feed(n.last(), true), None);
}

#[test]
fn an_unknown_total_changes_nothing() {
    let mut n = settled();
    assert_eq!(n.feed(Some(2), true), Some(2));
    assert_eq!(n.feed(None, true), None);
    assert_eq!(n.last(), Some(2));
    assert_eq!(n.feed(Some(2), true), None);
}

#[test]
fn failed_notice_has_a_default_action_and_says_click() {
    assert_eq!(incoming(1).summary, "1 unit failed");
    assert_eq!(incoming(3).summary, "3 units failed");
    let i = incoming(3);
    assert_eq!((i.app_name.as_str(), i.body.as_str(), i.urgency), ("alpheus", "Click to open Diagnostics", Urgency::Normal));
    assert_eq!(i.expire_ms, -1, "the server's default timeout");
    assert_eq!(i.actions.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), ["default"]);
    assert_eq!(i.tag.as_deref(), Some(FAILED_TAG));
}

/// Runs each `(again, total, serving)` turn on a settled notice and keeps the summary it said.
fn check(turns: &[(bool, Option<u32>, bool)], expected: &[Option<&str>]) {
    let mut n = settled();
    let said: Vec<Option<String>> = turns
        .iter()
        .map(|&(again, total, serving)| match n.deliver(again, total, serving) {
            Out::Nothing => None,
            Out::Notice(i) => Some(i.summary),
        })
        .collect();
    assert_eq!(said, expected.iter().map(|s| s.map(String::from)).collect::<Vec<_>>());
}

#[test]
fn a_rise_is_said_once_and_a_server_that_starts_late_says_the_last_total() {
    check(
        &[(false, Some(2), true), (false, Some(2), true), (false, Some(3), true)],
        &[Some("2 units failed"), None, Some("3 units failed")],
    );
    check(&[(false, Some(1), false), (true, None, true)], &[None, Some("1 unit failed")]);
}

#[test]
fn the_user_managers_count_starts_only_on_a_bus_that_exists() {
    use alpheus_session_bus::session_bus::hosting::Host;
    assert!(!start_plan(Host::Nothing), "no module asks for it");
    assert!(!start_plan(Host::NoBus), "no session bus");
    assert!(start_plan(Host::OnBus) && start_plan(Host::OwnBus));
}

#[test]
fn failed_defaults_and_settings() {
    let d = FailedConfig::default();
    assert_eq!((d.user_units, d.subscribe, d.notify), (true, true, false), "subscribe is on by default (an instant icon); no notice");
    assert_eq!(BarConfig::default().failed, d);
    assert_eq!(
        alpheus_sources_dbus::dbus::units::UnitsOptions::default().subscribe,
        d.subscribe,
        "the source's own default follows the config's"
    );
    assert_eq!(BarConfig::from_text("height = 22").unwrap().failed, d, "absent: defaults");
    let c = BarConfig::from_text("[failed]\nsubscribe = false\nnotify = true\n").unwrap();
    assert_eq!((c.failed.user_units, c.failed.subscribe, c.failed.notify), (true, false, true), "subscribe = false is still honoured");
    assert!(BarConfig::from_text("[failed]\nunits = 3\n").is_err(), "unknown keys are still rejected");
}
