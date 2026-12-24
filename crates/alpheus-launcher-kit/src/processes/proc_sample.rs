//! `ProcSample`, one process of the user as `/proc` gave it.

/// One process as `/proc` described it at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcSample {
    pub pid: i32,
    /// Field 22 of `stat`: when the process started, in clock ticks after boot. With the pid it
    /// names one process for ever; the pid alone can be reused.
    pub start: u64,
    pub name: String,
    pub cmdline: String,
    pub rss_kb: u64,
    /// User plus system time used so far, in clock ticks.
    pub ticks: u64,
    /// The machine's uptime when this sample was read, in hundredths of a second.
    pub uptime_cs: u64,
}
