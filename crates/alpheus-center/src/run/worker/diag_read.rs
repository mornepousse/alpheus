//! `DiagRead`, one read the Diag tab asks for.

use crate::config::center::check::Check;
use crate::diagnostics::query::JournalQuery;

/// A read of the Diag tab that is not one of the repeated domains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagRead {
    /// Services restarted at least this many times, of both managers.
    Restarts(u32),
    Crashes,
    BootTime,
    /// The declared health checks.
    Checks(Vec<Check>),
    /// The loaded service units of both managers (the journal's picker).
    ServiceUnits,
    Journal(JournalQuery),
    /// Whether this user can open the system journal's files (once per journal view).
    JournalReadable,
    /// `systemd-analyze blame` and `critical-chain`.
    BootReport,
    /// The bug report, built and redacted (the compositor's name is the Diag tab's health read).
    Report {
        compositor: String,
        restart_loop: u32,
    },
}
