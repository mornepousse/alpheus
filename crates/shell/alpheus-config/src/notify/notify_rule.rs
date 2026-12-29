//! `NotifyRule`, one rule of `[[notifications.rules]]`.

use crate::notify::rule_action::RuleAction;
use crate::notify::rule_urgency::RuleUrgency;
use serde::Deserialize;

/// At most this many `[[notifications.rules]]`.
pub const NOTIFY_RULES_MAX: usize = 32;
/// An app name longer than this never matches (the codec caps and cleans names).
pub const NOTIFY_RULE_APP_MAX: usize = 64;

/// One `[[notifications.rules]]` entry: the app's whole name (any case) and what to do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotifyRule {
    pub app: String,
    #[serde(default)]
    pub action: Option<RuleAction>,
    #[serde(default)]
    pub urgency: Option<RuleUrgency>,
}
