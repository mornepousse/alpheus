//! `LoadCtx`, what the load needs to know about the machine, and the boot time it reads.

/// What `load` needs to know about the machine, read by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadCtx {
    /// This boot's start, in Unix seconds (`/proc/stat`'s `btime`); None when unreadable, which
    /// drops any shutdown on file.
    pub boot_secs: Option<u64>,
    /// `[quick] poweroff` is set.
    pub has_poweroff: bool,
}

/// `/proc/stat`'s `btime` line: the boot time in Unix seconds.
pub fn parse_btime(text: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix("btime ")).and_then(|v| v.trim().parse().ok())
}

/// This boot's start in Unix seconds, read once at load; None when `/proc/stat` cannot be read.
pub fn boot_time_secs() -> Option<u64> {
    std::fs::read_to_string("/proc/stat").ok().as_deref().and_then(parse_btime)
}
