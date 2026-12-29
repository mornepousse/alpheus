//! What the Settings tab does with the worker's replies: rows, answers, the end of a change, the tick.

use crate::app::center::App;
use crate::app::center::tabs::settings::reset_target::ResetTarget;
use crate::app::center::tabs::settings::settings_answer::SettingsAnswer;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::settings::{REREAD_AFTER, edit, picker};
use crate::backends::settings::verdict::Verdict;
use crate::run::worker::op::Op;
use crate::run::worker::update::Update;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use alpheus_common::backends::daemon::NOT_RUNNING;
use alpheus_common::backends::result::BResult;
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::class::Class;
use alpheus_common::settings::keys::page::Page;
use std::time::Instant;

impl App {
    /// Opens on `page` of the Settings tab (`--page`).
    pub fn open_settings_page(&mut self, page: Page) {
        self.settings.set_page(page);
    }

    /// What the worker brought for this tab: the rows, the answer of a question, the end of a change.
    pub(in crate::app) fn settings_update(&mut self, u: Update, now: Instant) {
        match u {
            Update::Settings(r) => self.settings.load(r),
            Update::SettingsAnswer(op, r) => self.settings_answer(op, r, now),
            Update::Done(op, r) => {
                self.op_answered(&op);
                self.settings_done(op, r, now);
            }
            _ => {}
        }
    }

    /// Sends a change of `key` to `value`: asked first when it may restart the daemon, else set at
    /// once, and shown as saved without waiting.
    pub(in crate::app) fn settings_send(&mut self, key: &'static Key, value: String) {
        if key.class == Class::MayRestart {
            self.send_op(Op::Settings(SettingsOp::Check { key: key.path, value }));
        } else {
            self.settings.show(key.path, &value);
            self.send_op(Op::Settings(SettingsOp::Set { key: key.path, value }));
        }
    }

    /// An answer of the daemon to a change: the text box closes or keeps its refusal; the tab is
    /// read again, unless the daemon is about to restart.
    pub(in crate::app) fn settings_done(&mut self, op: Op, r: BResult<()>, now: Instant) {
        let Op::Settings(sop) = &op else { return };
        let boxed = edit::answered(self, sop, r.as_ref().err().map(ToString::to_string));
        match r {
            Ok(()) if self.settings.restarting => {
                self.settings.load(Err(NOT_RUNNING.to_string()));
                self.settings.restarting = true;
                self.settings.reread_at = Some(now + REREAD_AFTER);
            }
            Ok(()) => self.refresh_tab(now),
            Err(e) => {
                // A box shows the words itself; anywhere else the toast does.
                if !boxed {
                    let msg = format!("Settings: {e}");
                    self.status.error = Some(msg.clone());
                    self.toast(msg, true, now);
                }
                self.refresh_tab(now); // cancels what was shown ahead of the answer
            }
        }
    }

    /// A question's answer: a verdict (go on, or ask first), the page's TOML, the history's apps.
    pub(in crate::app) fn settings_answer(&mut self, op: SettingsOp, r: Result<SettingsAnswer, String>, now: Instant) {
        self.op_answered(&Op::Settings(op.clone()));
        match (op, r) {
            (SettingsOp::Check { key, value }, Ok(SettingsAnswer::Verdict(Verdict::Applies))) => {
                self.settings.show(key, &value);
                self.send_op(Op::Settings(SettingsOp::Set { key, value }));
            }
            (SettingsOp::Check { key, value }, Ok(SettingsAnswer::Verdict(Verdict::Restarts(reason)))) => {
                self.overlay = Overlay::Confirm(Confirm { action: Asked::Setting { key, value, reason }, yes_focused: false });
            }
            (SettingsOp::CheckReset(key), Ok(SettingsAnswer::Verdict(v))) => self.reset_verdict(ResetTarget::Key(key), v),
            (SettingsOp::CheckResetPage(page), Ok(SettingsAnswer::Verdict(v))) => self.reset_verdict(ResetTarget::Page(page), v),
            (SettingsOp::Toml(_), Ok(SettingsAnswer::Text(text))) => edit::toml_arrived(self, text, now),
            (SettingsOp::Apps, Ok(SettingsAnswer::Apps(apps))) => picker::arrived(self, apps),
            (SettingsOp::Check { .. } | SettingsOp::CheckReset(_) | SettingsOp::CheckResetPage(_), Err(e)) => {
                if !edit::refuse(self, &e) {
                    let msg = format!("Settings: {e}");
                    self.status.error = Some(msg.clone());
                    self.toast(msg, true, now);
                }
            }
            (_, Err(e)) => {
                self.overlay = Overlay::None;
                let msg = format!("Settings: {e}");
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
            }
            _ => {}
        }
    }

    /// The clock tick: reads the tab once after a confirmed restart, when the daemon is back.
    pub(in crate::app) fn settings_tick(&mut self, now: Instant) {
        if self.settings.reread_at.is_some_and(|t| now >= t) {
            self.settings.reread_at = None;
            self.refresh_tab(now);
        }
    }
}
