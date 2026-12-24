//! The words of a refusal, one per condition.

#[cfg(test)]
use alpheus_vocab::shield::shield_ask::ERR_BUSY;

/// The words of a refusal (`shield: not started (<why>)` in the log, the client's error line): one
/// wording per condition, whoever asked (a verb, the panel, the picker).
pub const ERR_UNKNOWN: &str = "the shield state is unknown";
pub const ERR_SAME: &str = "already in that state";
pub const ERR_NO_ALLOW: &str = "allow is not configured";
pub const ERR_OFF: &str = "the shield is off";
pub const ERR_NOT_CONFIGURED: &str = alpheus_common::wire::shield::NOT_CONFIGURED;
/// `shield allow <id>` for an id the last listing does not have.
pub const ERR_NO_SUCH: &str = "no such blocked device";
/// Every word a refusal may carry (the log's closed list).
#[cfg(test)]
pub const ERR_ALL: [&str; 7] = [ERR_BUSY, ERR_UNKNOWN, ERR_SAME, ERR_NO_ALLOW, ERR_OFF, ERR_NOT_CONFIGURED, ERR_NO_SUCH];
