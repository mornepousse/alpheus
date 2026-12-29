//! `DiagResult`, what a Diag read gave.

use crate::backends::diagnostics::check_result::CheckResult;
use crate::backends::diagnostics::journal_read::JournalRead;
use crate::diagnostics::analyze::Blame;
use crate::diagnostics::crashes::Crash;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::show::Restarts;
use alpheus_common::backends::result::BResult;

/// The answer to a `DiagRead`, of the same shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagResult {
    Restarts { system: BResult<Vec<Restarts>>, user: BResult<Vec<Restarts>> },
    Crashes(BResult<Vec<Crash>>),
    BootTime(BResult<String>),
    Checks(Vec<CheckResult>),
    ServiceUnits(BResult<Vec<(Scope, String)>>),
    Journal(BResult<JournalRead>),
    JournalReadable(bool),
    BootReport { blame: BResult<Vec<Blame>>, chain: BResult<Vec<String>> },
    Report(String),
}
