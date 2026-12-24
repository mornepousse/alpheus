//! What the Diag tab asks of the worker, and what it does with the answers: the reads, F5, the health rows.

use crate::app::center::App;
use crate::app::center::tabs::diagnostics::health_inputs::{HealthInputs, health_rows};
use crate::app::center::tabs::diagnostics::health_row::HealthRow;
use crate::app::center::tabs::diagnostics::view::View;
use crate::backends::diagnostics::check_result::CheckResult;
use crate::config::center::check::Check;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::diag_result::DiagResult;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use std::time::Instant;

impl App {
    /// The Session health rows as they stand.
    pub fn health_rows(&self) -> Vec<HealthRow> {
        let declared: Vec<(Check, Option<CheckResult>)> =
            self.config.diagnostics.checks.iter().enumerate().map(|(n, c)| (c.clone(), self.diag.checks.get(n).cloned())).collect();
        health_rows(&HealthInputs {
            read: self.diag.health.as_ref(),
            failed_user: &self.diag.failed_user,
            daemon: self.diag.daemon.as_ref(),
            checks: &declared,
        })
    }

    /// The reads made once per showing and on F5, not on the 5 s refresh: the loops, the crashes,
    /// the boot line, the declared checks, and the daemon check (a `failed-refresh`, which also
    /// makes the bar re-read its count).
    pub(crate) fn diagnostics_reads(&mut self) {
        let checks = self.config.diagnostics.checks.clone();
        self.requests.push(Request::Diag(DiagRead::Restarts(self.config.diagnostics.restart_loop)));
        self.requests.push(Request::Diag(DiagRead::Crashes));
        self.requests.push(Request::Diag(DiagRead::BootTime));
        self.requests.push(Request::Diag(DiagRead::Checks(checks)));
        self.requests.push(Request::Do(Op::FailedRefresh));
    }

    /// An answer of a Diag read: the journal view's own first, else the tab's lists.
    pub(crate) fn diag_update(&mut self, read: DiagRead, result: DiagResult, now: Instant) {
        if let Some(result) = self.journal_try(&read, result, now)
            && let Some(result) = self.report_views_try(result, now)
        {
            self.diag.apply(result);
        }
    }

    /// F5: everything again, now (not in the journal view, which reads for itself).
    pub fn diagnostics_refresh(&mut self, now: Instant) {
        if self.tab == crate::state::tab::Tab::Diagnostics && !self.diagnostics_refresh_held() {
            self.refresh_tab(now);
            self.diagnostics_reads();
        }
    }

    /// Whether the 5 s refresh is held back: the journal view makes its own reads, and the single
    /// worker thread is never queued behind more than one of them.
    pub(crate) fn diagnostics_refresh_held(&self) -> bool {
        self.tab == crate::state::tab::Tab::Diagnostics && matches!(self.diag.view, View::Journal(_))
    }

    /// Whether the failed-units domain is failing for both managers.
    pub(crate) fn domain_diag_failing(&self, d: Domain) -> bool {
        d == Domain::Failed && self.diag.failed_failing()
    }
}
