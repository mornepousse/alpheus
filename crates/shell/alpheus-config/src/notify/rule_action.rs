//! `RuleAction`, what a notification rule does.

use serde::Deserialize;

/// What a rule does with a matching notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    /// No bubble; kept in the history and counted unread.
    Mute,
    /// Answered to the sender, never stored.
    Drop,
}
