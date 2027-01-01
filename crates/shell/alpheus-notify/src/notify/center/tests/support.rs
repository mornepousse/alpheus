//! What the centre's tests share: a centre, notifications to send it, and what it then shows and keeps.

use crate::notify::center::Center;
use alpheus_config::notify::{
    notifications_config::NotificationsConfig, notify_rule::NotifyRule, rule_action::RuleAction, rule_urgency::RuleUrgency,
};
use alpheus_vocab::notify::action::Action;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;

pub(super) fn center() -> Center {
    Center::new(&NotificationsConfig::default(), false)
}

pub(super) fn note(app: &str, summary: &str) -> Incoming {
    Incoming {
        app_name: app.into(),
        replaces_id: 0,
        summary: summary.into(),
        body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
        value: None,
    }
}

pub(super) fn critical(app: &str, summary: &str) -> Incoming {
    Incoming { urgency: Urgency::Critical, ..note(app, summary) }
}

pub(super) fn hidden(summary: &str) -> Incoming {
    Incoming {
        app_name: "Fictional".into(),
        replaces_id: 0,
        summary: summary.into(),
        body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
        value: None,
    }
}

pub(super) fn with_actions(n: Incoming, keys: &[&str]) -> Incoming {
    Incoming { actions: keys.iter().map(|k| Action { key: k.to_string(), label: k.to_uppercase() }).collect(), ..n }
}

/// The ids of the bubbles shown, top first.
pub(super) fn shown(c: &Center) -> Vec<u32> {
    c.bubbles().iter().map(|s| s.entry.id).collect()
}

pub(super) fn history(c: &Center) -> Vec<&str> {
    c.history().map(|e| e.summary.as_str()).collect()
}

pub(super) fn live(c: &Center) -> usize {
    c.slots.iter().filter(|s| s.entry.live).count()
}

pub(super) fn ruled(rules: &[(&str, Option<RuleAction>, Option<RuleUrgency>)]) -> Center {
    let rules = rules.iter().map(|(app, action, urgency)| NotifyRule { app: (*app).into(), action: *action, urgency: *urgency }).collect();
    Center::new(&NotificationsConfig { rules, ..NotificationsConfig::default() }, false)
}

pub(super) const MUTE: Option<RuleAction> = Some(RuleAction::Mute);

pub(super) const DROP: Option<RuleAction> = Some(RuleAction::Drop);
