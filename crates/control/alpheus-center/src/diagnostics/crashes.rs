//! `coredumpctl list --json=short`.
//!
//! Never:
//! - launch a tool or open a file: the backend does that, and these only read what it printed;
//! - keep a field the view does not show: what journald or `coredumpctl` adds is dropped at the
//!   parse, so a secret in the environment or a command line is never carried;
//! - trust a text: everything from outside passes `text::clean_line` before it is kept.
//!
//! See: docs/features/control-center.md ("Diag"), docs/decisions.md (the Diag entries),
//! AGENTS.md ("No private data in fixtures or logs").

use alpheus_common::text::clean_line;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crash {
    /// Microseconds since the epoch.
    pub time_us: u64,
    pub pid: u32,
    pub signal: u8,
    pub core_present: bool,
    /// The executable's basename.
    pub exe_name: String,
}

/// The most crashes kept.
pub const MAX_CRASHES: usize = 20;

/// The crashes of `coredumpctl list --json=short`, at most MAX_CRASHES. No signal reads 0, no
/// executable an empty name; a core stored in the journal counts as present.
pub fn parse_crashes(json: &[u8]) -> Result<Vec<Crash>, String> {
    let list: Vec<serde_json::Value> = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    Ok(list
        .iter()
        .take(MAX_CRASHES)
        .map(|v| {
            let exe = v.get("exe").and_then(|x| x.as_str()).unwrap_or("");
            // Cleaned first: a control character must not hide a `/` from the split.
            let exe = clean_line(exe, 4096);
            let base = exe.rsplit('/').next().unwrap_or("");
            Crash {
                time_us: v.get("time").and_then(|x| x.as_u64()).unwrap_or(0),
                pid: v.get("pid").and_then(|x| x.as_u64()).and_then(|x| u32::try_from(x).ok()).unwrap_or(0),
                signal: v.get("sig").and_then(|x| x.as_u64()).and_then(|x| u8::try_from(x).ok()).unwrap_or(0),
                core_present: matches!(v.get("corefile").and_then(|x| x.as_str()), Some("present" | "journal")),
                exe_name: clean_line(base, 100),
            }
        })
        .collect())
}

/// The conventional name of a Linux signal number.
pub fn signal_name(n: u8) -> &'static str {
    const NAMES: [&str; 32] = [
        "none",
        "SIGHUP",
        "SIGINT",
        "SIGQUIT",
        "SIGILL",
        "SIGTRAP",
        "SIGABRT",
        "SIGBUS",
        "SIGFPE",
        "SIGKILL",
        "SIGUSR1",
        "SIGSEGV",
        "SIGUSR2",
        "SIGPIPE",
        "SIGALRM",
        "SIGTERM",
        "SIGSTKFLT",
        "SIGCHLD",
        "SIGCONT",
        "SIGSTOP",
        "SIGTSTP",
        "SIGTTIN",
        "SIGTTOU",
        "SIGURG",
        "SIGXCPU",
        "SIGXFSZ",
        "SIGVTALRM",
        "SIGPROF",
        "SIGWINCH",
        "SIGIO",
        "SIGPWR",
        "SIGSYS",
    ];
    NAMES.get(usize::from(n)).copied().unwrap_or("SIG?")
}
