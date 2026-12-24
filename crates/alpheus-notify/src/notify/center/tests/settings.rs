//! A change of the control center's notification keys reaching a running `Center`
//! (`Center::reconfigure`): what the next bubble, the stack and the history do with it.

use crate::notify::center::{
    Center,
    tests::support::{center, history, note, shown},
};
use alpheus_config::notify::{notifications_config::NotificationsConfig, notify_rule::NotifyRule, rule_action::RuleAction};
use alpheus_vocab::notify::incoming::Incoming;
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

// ---- the apps of the history, for the rules' picker ----

#[test]
fn apps_are_newest_first_each_once_at_most_32() {
    let t0 = Instant::now();
    let mut c = center();
    for (i, app) in ["Example Mail", "Fictional Chat", "example mail", "Other"].into_iter().enumerate() {
        c.notify(note(app, &format!("n{i}")), t0, 0);
    }
    assert_eq!(c.apps(), ["Other", "example mail", "Fictional Chat"], "newest first, a name once whatever its case");
    let mut c = Center::new(&NotificationsConfig { history: 200, ..NotificationsConfig::default() }, false);
    for i in 0..40 {
        c.notify(note(&format!("App {i}"), "x"), t0 + Duration::from_secs(i), 0);
    }
    let apps = c.apps();
    assert_eq!(apps.len(), 32);
    assert_eq!(apps[0], "App 39");
}

#[test]
fn history_zero_answers_an_empty_list() {
    let t0 = Instant::now();
    let mut c = Center::new(&NotificationsConfig { history: 0, ..NotificationsConfig::default() }, false);
    c.notify(note("Fictional Chat", "hi"), t0, 0);
    assert!(c.apps().is_empty());
    // A transient notification is not in the history either.
    let mut c = center();
    c.notify(Incoming { transient: true, ..note("Fictional Chat", "hi") }, t0, 0);
    assert!(c.apps().is_empty());
}

/// Review Focus 6: the name the picker gives is the one the matcher compares.
#[test]
fn a_picked_app_matches_its_next_notification() {
    let t0 = Instant::now();
    // The sender names itself in a case of its own.
    let mut c = center();
    c.notify(note("Fictional CHAT", "hi"), t0, 0);
    let picked = c.apps().remove(0);
    c.reconfigure(&NotificationsConfig { rules: vec![rule(&picked, RuleAction::Mute)], ..NotificationsConfig::default() }, t0);
    let id = c.notify(note("fictional chat", "again"), t0 + Duration::from_secs(2), 0);
    assert!(!c.entry(id).unwrap().live, "muted");
    // The sender gives no name, only its desktop entry: the label the panel shows would match nothing.
    let mut c = center();
    let anonymous = Incoming { desktop_entry: Some("org.example.Chat".into()), ..note("", "hi") };
    c.notify(anonymous.clone(), t0, 0);
    let picked = c.apps().remove(0);
    assert_eq!(picked, "org.example.Chat", "the desktop entry, not the label the panel shows");
    c.reconfigure(&NotificationsConfig { rules: vec![rule(&picked, RuleAction::Mute)], ..NotificationsConfig::default() }, t0);
    let id = c.notify(Incoming { summary: "again".into(), ..anonymous }, t0 + Duration::from_secs(2), 0);
    assert!(!c.entry(id).unwrap().live, "muted");
}
