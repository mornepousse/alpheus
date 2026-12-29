//! `HealthRow`, one line of the health section.

/// One line of the Session health section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthRow {
    pub ok: bool,
    pub text: String,
    /// What would fix it, shown and never run.
    pub fix: Option<String>,
}

/// One health row.
pub(super) fn row(ok: bool, text: impl Into<String>, fix: Option<String>) -> HealthRow {
    HealthRow { ok, text: text.into(), fix }
}
