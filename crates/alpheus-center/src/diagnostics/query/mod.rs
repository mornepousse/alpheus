//! A journal read as a typed query, and the one place that turns it into `journalctl` arguments.
//!
//! So nothing the user typed or a tool printed ever becomes an option (a unit is checked against
//! systemd's name characters and attached as `--unit=<name>`, a cursor against printable ASCII).
//!
//! Never:
//! - launch a tool or open a file: the backend does that, and these only read what it printed;
//! - keep a field the view does not show: what journald or `coredumpctl` adds is dropped at the
//!   parse, so a secret in the environment or a command line is never carried;
//! - trust a text: everything from outside passes `text::clean_line` before it is kept.
//!
//! See: docs/features/control-center.md ("Diag"), docs/decisions.md (the Diag entries),
//! AGENTS.md ("No private data in fixtures or logs").

pub mod priority;
pub mod scope;

use super::names::{valid_cursor, valid_unit};
use alpheus_common::diagnostics::query::preset::Preset;
use priority::Priority;
use scope::Scope;

/// The bug report's reads start with these: three fields, no more.
const REPORT_PREFIX: [&str; 4] = ["-o", "json", "--output-fields=MESSAGE,SYSLOG_IDENTIFIER,_COMM", "--no-pager"];

/// Every read starts with these.
pub(super) const PREFIX: [&str; 4] =
    ["-o", "json", "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM,_PID,_SYSTEMD_UNIT,_SYSTEMD_USER_UNIT", "--no-pager"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalQuery {
    pub preset: Preset,
    pub unit: Option<(Scope, String)>,
    pub priority: Priority,
    /// `--since=@<s> --until=@<u>`, in seconds since the epoch.
    pub since_until: Option<(u64, u64)>,
    /// Entries asked for (clamped to 1..=5,000).
    pub lines: u32,
    /// Follow reads: everything after this cursor, no line count.
    pub after_cursor: Option<String>,
    /// A follow read of a view that holds nothing yet (so no cursor): entries from this time on,
    /// in seconds since the epoch, so the whole boot is not read again each second.
    pub since: Option<u64>,
    /// The bug report's read: only the three fields it prints (never a command line, an
    /// environment or an id), not the view's seven.
    pub report_fields: bool,
}

impl JournalQuery {
    /// The preset's own starting point: its unit and its priority.
    pub fn new(preset: Preset, lines: u32) -> Self {
        JournalQuery {
            preset,
            unit: (preset == Preset::NetworkManager).then(|| (Scope::System, "NetworkManager.service".to_string())),
            priority: if preset == Preset::ErrorsThisBoot { Priority::Err } else { Priority::Any },
            since_until: None,
            lines,
            after_cursor: None,
            since: None,
            report_fields: false,
        }
    }

    /// This boot's errors, read for the bug report.
    pub fn report_errors(lines: u32) -> Self {
        JournalQuery { report_fields: true, ..JournalQuery::new(Preset::ErrorsThisBoot, lines) }
    }
}

/// The `journalctl` arguments of `q`; an invalid unit or cursor is an error and nothing is run.
pub fn journal_args(q: &JournalQuery) -> Result<Vec<String>, String> {
    let prefix = if q.report_fields { &REPORT_PREFIX } else { &PREFIX };
    let mut a: Vec<String> = prefix.iter().map(|s| s.to_string()).collect();
    if q.after_cursor.is_none() {
        a.push("-n".into());
        a.push(q.lines.clamp(1, 5000).to_string());
    }
    let mut add = |words: &[&str]| a.extend(words.iter().map(|w| w.to_string()));
    match q.preset {
        Preset::ErrorsThisBoot | Preset::NetworkManager => add(&["-b"]),
        Preset::Usb => add(&["-b", "-k", "--grep=usb", "--case-sensitive=false"]),
        Preset::SuspendResume => add(&["-b", "--grep=suspend|resume|hibernate|wakeup|sleep", "--case-sensitive=false"]),
        Preset::OutOfMemory => add(&["-b", "-k", "--grep=oom|killed process|out of memory", "--case-sensitive=false"]),
        Preset::Thermal => add(&["-b", "-k", "--grep=thermal|throttl", "--case-sensitive=false"]),
        Preset::Live | Preset::ServiceLogs => {}
    }
    if let Some((scope, unit)) = &q.unit {
        if !valid_unit(unit) {
            return Err("not a unit name".into());
        }
        if *scope == Scope::User {
            a.push("--user".into());
        }
        a.push(format!("--unit={unit}"));
    }
    if let Some(level) = q.priority.word() {
        a.push("-p".into());
        a.push(level.into());
    }
    if let Some((since, until)) = q.since_until {
        a.push(format!("--since=@{since}"));
        a.push(format!("--until=@{until}"));
    }
    if let (Some(since), None) = (q.since, q.since_until) {
        a.push(format!("--since=@{since}"));
    }
    if let Some(cursor) = &q.after_cursor {
        if !valid_cursor(cursor) {
            return Err("not a journal cursor".into());
        }
        a.push(format!("--after-cursor={cursor}"));
    }
    Ok(a)
}
