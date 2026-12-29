//! `Verdict`, the child's answer to one attempt.

/// The child's answer to one attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Fail,
    /// The password was right, the account is refused (expired, pam_access, faillock…): stay
    /// locked; the system's own message, cleaned and capped, possibly empty.
    AccountRefused(String),
}
