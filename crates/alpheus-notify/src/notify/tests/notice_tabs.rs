//! Tests of the notices that open a tab (`bubbles::click_action`): which click opens which tab, and the
//! clicks that open nothing. A real `Center`, no clock and no daemon.

use crate::notify::{center::Center, close_reason::CloseReason, notice_tabs::click_action};
use alpheus_bar::input::actions::ClickAction;
use alpheus_common::exec::argv::Argv;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::incoming::BATTERY_TAG;
use std::time::Instant;

fn center() -> Center {
    Center::new(&NotificationsConfig::default(), false)
}

/// The failed notice and the battery alerts, as the daemon posts them.
fn failed(c: &mut Center, now: Instant) -> u32 {
    c.notify(crate::failed::notice::incoming(2), now, 600)
}

/// A notice shaped as the battery alerts are (`battery/alert.rs` pins its own fields): the battery tag
/// and a `default` action.
fn battery(c: &mut Center, now: Instant) -> u32 {
    let mut n = crate::failed::notice::incoming(1);
    n.tag = Some(BATTERY_TAG.into());
    c.notify(n, now, 600)
}

fn revision(c: &Center, id: u32) -> u32 {
    c.entry(id).map_or(0, |e| e.revision)
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn ask(tab: &str) -> Option<ClickAction> {
    Some(ClickAction::Center(CenterAsk { tab: Some(tab.into()), then: None }))
}

#[test]
fn click_on_the_failed_notice_asks_for_diagnostics() {
    let (mut c, now) = (center(), Instant::now());
    let id = failed(&mut c, now);
    assert_eq!(click_action(&c, id, revision(&c, id), None), ask("diagnostics"));
}

#[test]
fn click_on_the_battery_notice_asks_for_power() {
    let (mut c, now) = (center(), Instant::now());
    let id = battery(&mut c, now);
    assert_eq!(click_action(&c, id, revision(&c, id), None), ask("power"));
}

#[test]
fn the_user_command_gets_the_tab() {
    let (mut c, now) = (center(), Instant::now());
    let id = failed(&mut c, now);
    let open = Argv::fixed(&["my-opener", "{tab}"]);
    assert_eq!(click_action(&c, id, revision(&c, id), Some(&open)), Some(ClickAction::Run(Argv::fixed(&["my-opener", "diagnostics"]))));
}

#[test]
fn a_dismiss_opens_nothing() {
    let (mut c, now) = (center(), Instant::now());
    let id = failed(&mut c, now);
    let rev = revision(&c, id);
    // A late click on a replaced notice (an older revision).
    assert_eq!(click_action(&c, id, rev + 1, None), None);
    // A click on a notice that was closed, or never was.
    c.close(id, CloseReason::Dismissed, now);
    assert_eq!(click_action(&c, id, rev, None), None);
    assert_eq!(click_action(&c, 999, 1, None), None);
}

#[test]
fn a_notice_without_the_tag_or_the_default_action_opens_nothing() {
    let (mut c, now) = (center(), Instant::now());
    // Another alpheus notice (a copy failure, say): no tag of the table.
    let mut other = crate::failed::notice::incoming(1);
    other.tag = Some("other".into());
    let id = c.notify(other, now, 600);
    assert_eq!(click_action(&c, id, revision(&c, id), None), None);
    // The right tag without a `default` action: the click only dismisses.
    let mut bare = crate::failed::notice::incoming(1);
    bare.actions.clear();
    let id = c.notify(bare, now, 600);
    assert_eq!(click_action(&c, id, revision(&c, id), None), None);
}
