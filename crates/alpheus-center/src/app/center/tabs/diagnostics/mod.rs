//! The Diag tab's state: what `systemctl`, `coredumpctl` and the health checks last said, the view it
//! shows (the overview, or one of the three views opened from it) and the rules that turn those reads
//! into rows.
//!
//! The tab reads only while it is shown. The failed units and the health checks go to the worker
//! every 5 seconds (`TabSpec.refresh`) as `Request::Refresh(vec![Domain::Failed, Domain::Health])`;
//! the loops, the crashes, the boot line and the declared checks are `Request::Diag` reads made
//! once per showing and on F5 (with a `Request::Do(Op::FailedRefresh)`). The journal view (`journal.rs`) and the boot and bug reports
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
pub mod section;
pub mod view;
pub mod wayland_health;

use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::diagnostics::health_inputs::{HealthInputs, health_rows};
use crate::app::center::tabs::diagnostics::health_read::HealthRead;
use crate::app::center::tabs::diagnostics::health_row::HealthRow;
use crate::app::center::tabs::diagnostics::section::Section;
use crate::app::center::tabs::diagnostics::view::View;
use crate::app::center::{App, TOAST_TTL};
use crate::backends::diagnostics::check_result::CheckResult;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::config::center::check::Check;
use crate::diagnostics::crashes::Crash;
use crate::diagnostics::names::valid_unit;
use crate::diagnostics::query::JournalQuery;
use crate::diagnostics::query::preset::Preset;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::show::Restarts;
use crate::diagnostics::units::FailedUnit;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::diag_result::DiagResult;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::toast::Toast;
use alpheus_common::text::clean_line;
use std::time::Instant;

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

    /// The overview's focusable rows, in the order the view draws them. A section whose tool is
    /// missing has none.
    pub(crate) fn diag_items(&self) -> Vec<Item> {
        if self.diag.view != View::Overview {
            return Vec::new();
        }
        let d = &self.diag;
        let mut v: Vec<DiagItem> = Vec::new();
        // A health row is focusable only while it fails.
        for (i, row) in self.health_rows().iter().enumerate() {
            if !row.ok {
                v.push(DiagItem::HealthRow(i));
            }
        }
        for (scope, section) in [(Scope::System, &d.failed_system), (Scope::User, &d.failed_user)] {
            if !section.missing() {
                v.extend(section.list().iter().map(|u| DiagItem::Failed(scope, u.unit.clone())));
            }
        }
        for (scope, section) in [(Scope::System, &d.loops_system), (Scope::User, &d.loops_user)] {
            if !section.missing() {
                v.extend(section.list().iter().map(|l| DiagItem::Loop(scope, l.unit.clone())));
            }
        }
        if !d.crashes.missing() {
            v.extend((0..d.crashes.list().len()).map(DiagItem::Crash));
        }
        if !d.boot.is_failed() {
            v.push(DiagItem::Boot);
        }
        v.extend(Preset::ALL.map(DiagItem::Preset));
        v.push(DiagItem::Report);
        v.into_iter().map(Item::Diag).collect()
    }

    /// Opens a view over the overview, remembering the overview's selection.
    pub(in crate::app) fn open_diag_view(&mut self, view: View) {
        self.diag.saved_focus = self.focus;
        self.focus = 0;
        self.diag.view = view;
        self.diag.touched = false;
    }

    /// Esc in a view: back to the overview, its selection where it was.
    pub(in crate::app) fn close_diag_view(&mut self) {
        self.diag.view = View::Overview;
        self.diag.touched = true; // the selection is where the person left it
        self.focus = self.diag.saved_focus;
        self.clamp_focus();
    }

    /// A key was pressed on the tab.
    pub(crate) fn diag_touch(&mut self) {
        self.diag.touched = true;
    }

    /// Enter on an overview row.
    pub(crate) fn diag_activate(&mut self, item: DiagItem) {
        let lines = self.config.diagnostics.journal_lines;
        match item {
            DiagItem::HealthRow(_) => {}
            DiagItem::Failed(scope, unit) | DiagItem::Loop(scope, unit) => {
                self.journal_open(JournalQuery { unit: Some((scope, unit)), ..JournalQuery::new(Preset::ServiceLogs, lines) });
            }
            DiagItem::Crash(i) => {
                let Some(c) = self.diag.crashes.list().get(i) else { return };
                let secs = c.time_us / 1_000_000;
                self.journal_open(JournalQuery {
                    since_until: Some((secs.saturating_sub(60), secs.saturating_add(5))),
                    ..JournalQuery::new(Preset::ServiceLogs, lines)
                });
            }
            DiagItem::Boot => self.boot_open(),
            DiagItem::Preset(p) => self.journal_open(JournalQuery::new(p, lines)),
            DiagItem::Report => self.report_open(),
        }
    }

    /// A click on an overview row. A unit is selected first (its keys then apply), and a second
    /// click opens its journal; the other rows act at once. True when it was handled here.
    pub(crate) fn diag_click(&mut self, i: usize) -> bool {
        let was = self.focus == i && self.diag.touched;
        self.diag.touched = true;
        self.focus = i;
        match self.focused() {
            Some(Item::Diag(DiagItem::HealthRow(_))) => {}
            Some(Item::Diag(item @ (DiagItem::Failed(..) | DiagItem::Loop(..)))) => {
                if was {
                    self.diag_activate(item);
                }
            }
            Some(Item::Diag(item)) => self.diag_activate(item),
            _ => return false,
        }
        true
    }

    /// The unit under the cursor, when it is a failed or looping one.
    fn diag_unit(&self) -> Option<(Scope, String)> {
        match self.focused()? {
            Item::Diag(DiagItem::Failed(s, u) | DiagItem::Loop(s, u)) => Some((s, u)),
            _ => None,
        }
    }

    /// Whether `r` and `c` do something on the row under the cursor (the key hints follow).
    pub fn unit_keys_apply(&self) -> bool {
        match self.diag_unit() {
            Some((scope, _)) => scope == Scope::User || self.config.diagnostics.system_actions,
            None => false,
        }
    }

    /// `r` and `c` on a unit. Restarts ask first, a user unit's reset does not; a system unit's
    /// actions run in the TUI's own window (systemd asks for the password there).
    fn unit_action(&mut self, action: UnitAction) {
        let Some((scope, unit)) = self.diag_unit() else { return };
        if !self.unit_keys_apply() {
            return;
        }
        match (scope, action) {
            (Scope::User, UnitAction::ResetFailed) => self.send_op(Op::UnitUser(action, unit)),
            _ => self.overlay = Overlay::UnitConfirm { scope, unit, action, yes_focused: false },
        }
    }

    /// The unit confirmation answered yes: a user unit goes to the worker, a system one waits for
    /// the loop to run it in the TUI's window.
    pub(crate) fn run_unit(&mut self, scope: Scope, unit: String, action: UnitAction) {
        match scope {
            Scope::User => self.send_op(Op::UnitUser(action, unit)),
            Scope::System if !valid_unit(&unit) => {
                // A name from a list is checked again before it can become an argument.
                self.status.error = Some("not a unit name".into());
            }
            Scope::System => self.system_unit = Some((action, unit)),
        }
    }

    /// The system-unit action to run in the TUI's own window (empties the slot).
    pub fn take_system_unit(&mut self) -> Option<(UnitAction, String)> {
        self.system_unit.take()
    }

    /// The command line of a system-unit action. It never goes through the executor: systemd asks
    /// for authorisation on the terminal it is given.
    pub fn system_unit_argv(job: &(UnitAction, String)) -> Vec<String> {
        let verb = match job.0 {
            UnitAction::Restart => "restart",
            UnitAction::ResetFailed => "reset-failed",
        };
        ["systemctl", verb, "--", job.1.as_str()].map(String::from).to_vec()
    }

    /// What the window says before it runs: the exact command, and how to stop waiting.
    pub fn system_unit_intro(job: &(UnitAction, String)) -> String {
        format!("Running {} (Ctrl+C stops waiting)", Self::system_unit_argv(job).join(" "))
    }

    /// The window's command ended.
    pub fn system_unit_done(&mut self, job: &(UnitAction, String), r: Result<(), String>, now: Instant) {
        self.focused = true; // the focus events were not read while the tool ran
        let unit = clean_line(&job.1, 80);
        let (text, error) = match r {
            Ok(()) => (
                match job.0 {
                    UnitAction::Restart => format!("Restarted: {unit}"),
                    UnitAction::ResetFailed => format!("Cleared: {unit}"),
                },
                false,
            ),
            Err(e) => (format!("{unit}: {}", clean_line(&e, 120)), true),
        };
        if error {
            self.status.error = Some(text.clone());
        } else {
            self.status.error = None;
            self.status.last = Some(text.clone());
        }
        self.toasts.push(Toast { text, error, until: now + TOAST_TTL });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        self.after_unit_action(now);
    }

    /// Whatever the outcome, the bar's count and the list are read again.
    pub(crate) fn after_unit_action(&mut self, now: Instant) {
        self.requests.push(Request::Do(Op::FailedRefresh));
        self.refresh_tab(now);
    }

    /// The Diag tab's own keys; true when it took the action.
    pub(crate) fn diagnostics_action(&mut self, a: crate::state::intent::action::Action, now: Instant) -> bool {
        use crate::state::intent::action::Action;
        if self.tab != crate::state::tab::Tab::Diagnostics {
            return false;
        }
        match a {
            Action::Back if self.diag.view != View::Overview => self.close_diag_view(),
            Action::UnitRestart => self.unit_action(UnitAction::Restart),
            Action::UnitReset => self.unit_action(UnitAction::ResetFailed),
            Action::Refresh => self.diagnostics_refresh(now),
            _ => return false,
        }
        true
    }

    /// Whether the failed-units domain is failing for both managers.
    pub(crate) fn domain_diag_failing(&self, d: Domain) -> bool {
        d == Domain::Failed && self.diag.failed_failing()
    }
}

#[cfg(test)]
mod tests;
