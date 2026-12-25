//! The Diag tab's state: what `systemctl`, `coredumpctl` and the health checks last said.
//! It holds the view shown (the overview, or one of the three views opened from it) and the rules that turn those reads
//! into rows.
//!
//! The tab reads only while it is shown. The failed units and the health checks go to the worker
//! every 5 seconds (`TabSpec.refresh`) as `Request::Refresh(vec![Domain::Failed, Domain::Health])`;
//! the loops, the crashes, the boot line and the declared checks are `Request::Diag` reads made
//! once per showing and on F5 (with a `Request::Do(Op::FailedRefresh)`). The journal view (`journal.rs`) an
//! (`report_views.rs`) are views of this tab with state of their own.
//!
//! Never:
//! - run a tool: the worker runs `systemctl`, `journalctl` and the others; the one command that does
//!   not go through the executor, a system unit's restart or reset, runs in the control center's own
//!   window so that systemd asks for authorisation there (never `sudo` or `pkexec`);
//!   The one exception is `health()`, which only the worker thread calls: it reads the session
//!   environment through the backend, connects to the compositor's socket and checks the Wayland
//!   socket file;
//! - run a fix: a failing health row shows what would fix it, and nothing here runs it;
//! - write to a compositor: `socket_answers` connects to a socket and closes it at once;
//! - draw anything: `views/diagnostics/` draws the tab from this state.
//!
//! See: docs/features/control-center.md.

pub mod compositor_health;
pub mod diag_item;
pub mod health_inputs;
pub mod health_read;
pub mod health_row;
mod overview;
mod reads;
pub mod section;
mod units;
pub mod view;
pub mod wayland_health;

use crate::app::center::tabs::diagnostics::health_read::HealthRead;
use crate::app::center::tabs::diagnostics::section::Section;
use crate::app::center::tabs::diagnostics::view::View;
use crate::backends::diagnostics::check_result::CheckResult;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::diagnostics::crashes::Crash;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::show::Restarts;
use crate::diagnostics::units::FailedUnit;
use crate::run::worker::diag_result::DiagResult;
use crate::state::loadable::Loadable;
use alpheus_common::text::clean_line;

pub use super::journal::JournalView;
pub use super::report_views::ReportView;
pub use crate::app::center::tabs::report_views::boot_view::BootView;

/// What the Diag tab keeps: the last good list of each section, the checks and the health read, and
/// which view is open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagnosticsTab {
    pub failed_system: Section<FailedUnit>,
    pub failed_user: Section<FailedUnit>,
    pub loops_system: Section<Restarts>,
    pub loops_user: Section<Restarts>,
    pub crashes: Section<Crash>,
    /// The first line of `systemd-analyze time`.
    pub boot: Loadable<String>,
    /// The declared checks' last outcomes, in the config's order (empty before the first read).
    pub checks: Vec<CheckResult>,
    pub health: Option<HealthRead>,
    /// What the daemon answered to the last `failed-refresh`.
    pub daemon: Option<PokeAnswer>,
    pub view: View,
    /// The overview's selection, kept while a view covers it.
    pub saved_focus: usize,
    /// A key or a click has moved the selection since the view was shown: until then the row that
    /// is focused by default is not "already selected", so a first click only selects it.
    pub(in crate::app) touched: bool,
}

/// `s` cut to `max` characters in the middle (`head…tail`): a unit's end (`-a.service`) is what tells
/// two long names apart.
pub fn middle_cut(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let tail = max.saturating_sub(1).div_ceil(2);
    let head = max.saturating_sub(1) - tail;
    let mut out: String = s.chars().take(head).collect();
    out.push('…');
    out.extend(s.chars().skip(n - tail));
    out
}

/// "Restart mnt-data.mount (system)?": what the unit confirmation asks, with the unit name cut in
/// the middle to `max_unit` characters: the dialog passes its own width, so the wrapping never has
/// to cut the name's end off.
pub fn unit_question_cut(scope: Scope, unit: &str, action: UnitAction, max_unit: usize) -> String {
    let verb = match action {
        UnitAction::Restart => "Restart",
        UnitAction::ResetFailed => "Clear the failed state of",
    };
    let unit = middle_cut(&clean_line(unit, 256), max_unit);
    match scope {
        Scope::User => format!("{verb} {unit} (user)?"),
        Scope::System => format!("{verb} {unit} (system)? systemd will ask for your password in this window."),
    }
}

impl DiagnosticsTab {
    /// The failed-units domain is failing for both managers (its re-read is slowed).
    pub fn failed_failing(&self) -> bool {
        self.failed_system.error.is_some() && self.failed_user.error.is_some()
    }

    /// Keeps the answer of a read of the overview's lists; the answers that belong to a view are
    /// kept by that view (`journal.rs`, `report_views.rs`) and ignored here.
    pub fn apply(&mut self, result: DiagResult) {
        match result {
            DiagResult::Restarts { system, user } => {
                self.loops_system.set(system);
                self.loops_user.set(user);
            }
            DiagResult::Crashes(r) => self.crashes.set(r),
            DiagResult::BootTime(r) => self.boot = r.into(),
            DiagResult::Checks(results) => self.checks = results,
            // The journal, its picker and the boot report are kept by their views.
            DiagResult::ServiceUnits(_)
            | DiagResult::Journal(_)
            | DiagResult::JournalReadable(_)
            | DiagResult::BootReport { .. }
            | DiagResult::Report(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
