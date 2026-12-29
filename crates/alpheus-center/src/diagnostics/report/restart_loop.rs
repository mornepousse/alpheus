//! `ReportLoop`, a unit restarting in a loop as the bug report lists it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportLoop {
    pub unit: String,
    pub scope: &'static str,
    pub restarts: u32,
}
