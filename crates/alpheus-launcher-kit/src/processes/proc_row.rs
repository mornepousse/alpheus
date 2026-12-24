//! `ProcRow`, one row of the kill list.

/// One line of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcRow {
    pub pid: i32,
    pub start: u64,
    pub name: String,
    pub cmdline: String,
    pub rss_kb: u64,
    /// Share of one core since the previous snapshot: None until there is one.
    pub cpu_pct: Option<f32>,
}
