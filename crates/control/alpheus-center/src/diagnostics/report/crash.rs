//! `ReportCrash`, a crash as the bug report lists it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportCrash {
    /// "Nov 20 14:02".
    pub time: String,
    pub exe: String,
    pub signal: String,
}
