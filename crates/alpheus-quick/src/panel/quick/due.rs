//! What the quick panel's one timer finds due, and the levels flushed when the panel closes.
//!
//! Due are the sliders' levels sent, the re-reads asked and the details' own deadlines.
//!
//! Never: run a command (each is handed back), log a command's argv, or panic. Same guardrails as
//! `mod.rs`.

use super::Quick;
use super::commands::{brightness_command, kbd_command, volume_command};
use super::follow::SETTLE;
use crate::panel::due::Due;
use crate::panel::quick_action::QuickAction;
use alpheus_config::panels::toggle::Toggle;
use std::time::Instant;

impl Quick {
    /// At `now`: what is due, cleared (the levels that waited, the re-reads to do, the question gone).
    pub fn due(&mut self, now: Instant) -> Due {
        let mut d = Due::default();
        // `extend` on an `Option` adds its one command, or nothing when it is `None`.
        match self.volume.due(now) {
            Some(true) => d.run.extend(self.volume_level.map(volume_command)),
            // Quiet: the level sent stands until pw-dump reports it (`fit`), SETTLE at most.
            Some(false) if self.volume_level.is_some() => self.volume_settle = Some(now + SETTLE),
            _ => {}
        }
        if self.volume_settle.is_some_and(|at| at <= now) {
            self.volume_settle = None;
            self.volume_level = None;
            d.redraw = true;
        }
        match self.brightness.due(now) {
            Some(true) => d.run.extend(self.backlight.as_ref().map(brightness_command)),
            // Quiet: re-read; a reading that differs is kept back until SETTLE (`set_backlight`).
            Some(false) => {
                d.backlight = true;
                self.brightness_settle = Some(now + SETTLE);
            }
            None => {}
        }
        if self.brightness_settle.is_some_and(|at| at <= now) {
            // One last re-read, taken whatever it says.
            self.brightness_settle = None;
            d.backlight = true;
        }
        match self.kbd_pace.due(now) {
            Some(true) => d.run.extend(self.kbd.as_ref().map(kbd_command)),
            // Quiet: re-read; a reading that differs is kept back until SETTLE (`set_kbd_reread`).
            Some(false) => {
                d.kbd = true;
                self.kbd_settle = Some(now + SETTLE);
            }
            None => {}
        }
        if self.kbd_settle.is_some_and(|at| at <= now) {
            // One last re-read, taken whatever it says.
            self.kbd_settle = None;
            d.kbd = true;
        }
        if self.reread_airplane.is_some_and(|at| at <= now) {
            self.reread_airplane = None;
            d.airplane = true;
        }
        for t in Toggle::ALL {
            let i = t.index();
            if self.reread_toggles[i].is_some_and(|at| at <= now) {
                self.reread_toggles[i] = None;
                d.toggles[i] = true;
            }
        }
        let (run, redraw) = self.step_session(now);
        d.run.extend(run);
        d.redraw |= redraw;
        let (run, failed, redraw) = self.wifi.due(now);
        d.run.extend(run);
        d.wifi_failed = failed;
        d.redraw |= redraw;
        let (orders, log, redraw) = self.bt.due(now);
        d.bt_orders = orders;
        d.bt_logs.extend(log);
        d.redraw |= redraw;
        let (failed, redraw) = self.vpn.due(now);
        d.vpn_failed = failed;
        d.redraw |= redraw;
        d.redraw |= self.shield.due(now);
        d.shield_failed = std::mem::take(&mut self.shield.row_failed_due);
        d
    }

    /// The panel closes: the levels still waiting for their window, sent now (never lost).
    pub fn flush(&mut self) -> Vec<QuickAction> {
        let mut v = Vec::new();
        if std::mem::take(&mut self.volume.waiting) {
            v.extend(self.volume_level.map(volume_command));
        }
        if std::mem::take(&mut self.brightness.waiting) {
            v.extend(self.backlight.as_ref().map(brightness_command));
        }
        if std::mem::take(&mut self.kbd_pace.waiting) {
            v.extend(self.kbd.as_ref().map(kbd_command));
        }
        v
    }

    /// `program` failed to start: true the first time this open (log it), false after, so a program
    /// that is missing is logged once.
    pub fn note_failure(&mut self, program: &str) -> bool {
        if self.failed.iter().any(|p| p == program) {
            return false;
        }
        self.failed.push(program.to_string());
        true
    }
}
