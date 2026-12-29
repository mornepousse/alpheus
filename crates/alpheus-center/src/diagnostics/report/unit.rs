//! `ReportUnit`, a failed unit as the bug report lists it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportUnit {
    pub unit: String,
    /// "system" or "user".
    pub scope: &'static str,
    pub description: String,
}
