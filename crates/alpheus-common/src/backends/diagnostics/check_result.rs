//! `CheckResult`, a declared check's outcome.

/// A declared check's outcome: exit 0 is fine, else the first line of what it printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub ok: bool,
    pub detail: String,
}
