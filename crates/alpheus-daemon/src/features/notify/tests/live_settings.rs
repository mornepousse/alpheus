//! A change of the control center's notification keys reaching a running `Center`
//! (`Center::reconfigure`): what the next bubble, the stack and the history do with it.

use super::{center, history, note, shown};
use crate::config::{NotificationsConfig, NotifyRule, RuleAction};
use crate::features::notify::Center;
use std::time::{Duration, Instant};

fn expiry(c: &Center, id: u32) -> Option<Instant> {
    c.slots[c.position(id).unwrap()].expiry
}

fn rule(app: &str, action: RuleAction) -> NotifyRule {
    NotifyRule { app: app.into(), action: Some(action), urgency: None }
}

#[test]
fn timeouts_apply_to_the_next_bubble() {
    let t0 = Instant::now();
    let mut c = center();
    let before = c.notify(note("Fictional Chat", "one"), t0, 0);
    assert_eq!(expiry(&c, before), Some(t0 + Duration::from_secs(5)));
    c.reconfigure(&NotificationsConfig { timeout: 9, ..NotificationsConfig::default() }, t0);
    let after = c.notify(note("Example Mail", "two"), t0, 0);
    assert_eq!(expiry(&c, after), Some(t0 + Duration::from_secs(9)), "the next bubble takes the new time");
    assert_eq!(expiry(&c, before), Some(t0 + Duration::from_secs(5)), "the one on screen keeps its own");
}

#[test]
fn max_visible_relayouts_at_the_next_stack_change() {
    let t0 = Instant::now();
    let mut c = center();
    let ids: Vec<u32> = (0..4).map(|i| c.notify(note("Fictional Chat", &format!("n{i}")), t0, 0)).collect();
    assert_eq!(shown(&c).len(), 4);
    c.reconfigure(&NotificationsConfig { max_visible: 2, ..NotificationsConfig::default() }, t0);
    assert_eq!(shown(&c).len(), 2, "the stack follows");
    assert_eq!(expiry(&c, ids[0]), None, "the ones pushed out wait without a clock");
    c.reconfigure(&NotificationsConfig { max_visible: 4, ..NotificationsConfig::default() }, t0);
    assert_eq!(shown(&c).len(), 4);
    assert!(expiry(&c, ids[0]).is_some(), "and are timed again when they have room");
}

#[test]
fn history_shrink_trims_at_once_newest_kept() {
    let t0 = Instant::now();
    let mut c = center();
    for s in ["a", "b", "c", "d", "e"] {
        c.notify(note("Fictional Chat", s), t0, 0);
    }
    assert_eq!(history(&c), ["e", "d", "c", "b", "a"]);
    c.reconfigure(&NotificationsConfig { history: 2, ..NotificationsConfig::default() }, t0);
    assert_eq!(history(&c), ["e", "d"], "the newest stay");
    c.reconfigure(&NotificationsConfig { history: 0, ..NotificationsConfig::default() }, t0);
    assert_eq!(c.history().count(), 0);
}

#[test]
fn a_new_rule_applies_to_the_next_notification() {
    let t0 = Instant::now();
    let mut c = center();
    c.reconfigure(&NotificationsConfig { rules: vec![rule("Fictional Chat", RuleAction::Mute)], ..NotificationsConfig::default() }, t0);
    let id = c.notify(note("fictional chat", "hi"), t0, 0);
    assert!(!c.entry(id).unwrap().live, "muted: no bubble");
    c.reconfigure(&NotificationsConfig::default(), t0);
    let id = c.notify(note("fictional chat", "again"), t0 + Duration::from_secs(2), 0);
    assert!(c.entry(id).unwrap().live, "the rule is gone");
}
