//! `RuleUrgency`, the urgency a notification rule sets.

use serde::Deserialize;

/// The urgency a rule gives a matching notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleUrgency {
    Low,
    Normal,
    Critical,
}
