//! Diagnostics: systemd's own tools read through `Executor::capture`, plus the report's clipboard program.
//!
//! The tools are `systemctl`, `journalctl`, `coredumpctl` and `systemd-analyze`, read with a
//! deadline, a byte cap and a line cap, the process group killed after. Only the Diag tab's
//! worker calls these.
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

pub mod check_result;
pub mod journal_read;
pub mod no_poke;
pub mod poke;
pub mod poke_answer;
pub mod socket_poke;
pub mod systemd;
pub mod unit_action;

use crate::config::check::Check;
use crate::diagnostics::analyze::Blame;
use crate::diagnostics::crashes::Crash;
use crate::diagnostics::query::JournalQuery;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::show::Restarts;
use crate::diagnostics::units::FailedUnit;
use alpheus_common::backends::result::BResult;
use alpheus_common::exec::argv::Argv;
use check_result::CheckResult;
use journal_read::JournalRead;
use unit_action::UnitAction;

pub trait Diagnostics: Send + Sync {
    fn failed(&self, scope: Scope) -> BResult<Vec<FailedUnit>>;
    /// Services restarted at least `threshold` times, highest first.
    fn restarts(&self, scope: Scope, threshold: u32) -> BResult<Vec<Restarts>>;
    /// The loaded service units' names, sorted, at most 512 (the journal picker).
    fn service_units(&self, scope: Scope) -> BResult<Vec<String>>;
    fn crashes(&self) -> BResult<Vec<Crash>>;
    /// The first line of `systemd-analyze time`.
    fn boot_time(&self) -> BResult<String>;
    fn blame(&self, max: usize) -> BResult<Vec<Blame>>;
    fn critical_chain(&self, max_lines: usize) -> BResult<Vec<String>>;
    /// The user environment's `names`, nothing else kept.
    fn session_env(&self, names: &[&str]) -> BResult<Vec<(String, String)>>;
    fn systemd_version(&self) -> BResult<String>;
    fn journal(&self, query: &JournalQuery) -> BResult<JournalRead>;
    /// A user unit's restart (queued, not waited for) or reset-failed.
    fn user_action(&self, action: UnitAction, unit: &str) -> BResult<()>;
    /// Puts `text` on the standard input of the copy program `argv`.
    fn copy(&self, argv: &Argv, text: &str) -> BResult<()>;
    fn check(&self, check: &Check) -> CheckResult;
    /// Whether this user can open the system journal's files (a member of `systemd-journal`,
    /// `adm` or `wheel`); false means `journalctl` shows only that user's own messages.
    fn journal_readable(&self) -> bool;
    /// The bug report, built and redacted: what shows is what is copied.
    fn report(&self, compositor: &str, restart_loop: u32) -> String;
}
