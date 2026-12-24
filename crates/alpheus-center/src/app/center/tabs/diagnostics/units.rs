//! What the Diag tab does to a unit: restart or reset it, run a system unit's action, report the outcome.

use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::diagnostics::view::View;
use crate::app::center::{App, TOAST_TTL};
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::diagnostics::names::valid_unit;
use crate::diagnostics::query::scope::Scope;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::state::toast::Toast;
use alpheus_common::text::clean_line;
use std::time::Instant;

impl App {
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
}
