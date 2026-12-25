//! The quick panel's sound outputs and headset, and the readings the wiring sets while it is open.
//!
//! The readings are the sinks, the backlights, airplane mode and the toggles.
//!
//! Never: run a command (each is handed back), log a command's argv, or panic. Same guardrails as
//! `mod.rs`.

use super::{Quick, argv, moved, nav, run};
use crate::panel::quick_action::QuickAction;
use alpheus_common::radios::kbd_backlight::{Kbd, reread::KbdReread};
use alpheus_common::radios::rfkill::airplane::Airplane;
use alpheus_config::panels::toggle::Toggle;
use alpheus_sources::backlight::Reread;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::headset_mode::HeadsetMode;
use alpheus_sources::sound::sink::Sink;
use alpheus_surface::keys::key::Key;

impl Quick {
    /// Keys in the outputs detail: ↑ ↓ Home End move, Enter makes the sink the default, Esc or ←
    /// go back to the rows (the volume still selected).
    pub(super) fn detail_key(&mut self, k: Key) -> QuickAction {
        let at = self.sinks.iter().position(|s| Some(s.id) == self.sink).unwrap_or(0);
        match k {
            Key::Escape | Key::Left => {
                self.detail = false;
                self.top = 0;
                return QuickAction::Redraw;
            }
            Key::Enter => return self.choose_sink(at),
            _ => {}
        }
        let Some(to) = nav(k, Some(at), self.sinks.len()) else { return QuickAction::Nothing };
        let to = self.sinks.get(to).map(|s| s.id);
        moved(&mut self.sink, to)
    }

    /// `wpctl set-default <id>` for the i-th sink.
    pub(super) fn choose_sink(&self, i: usize) -> QuickAction {
        match self.sinks.get(i) {
            Some(s) => {
                QuickAction::Run { argv: argv(&["wpctl", "set-default", &s.id.to_string()]), what: format!("default sink {}", s.id) }
            }
            None => QuickAction::Nothing,
        }
    }

    /// The other mode of the headset: `wpctl set-profile` with that mode's profile index.
    pub(super) fn switch_headset(&self) -> QuickAction {
        let Some(h) = &self.headset else { return QuickAction::Nothing };
        let (index, what) = match h.active {
            HeadsetMode::HiFi => (h.mic, "headset mode mic"),
            HeadsetMode::Mic => (h.hifi, "headset mode hi-fi"),
        };
        run(&["wpctl", "set-profile", &h.device.to_string(), &index.to_string()], what)
    }

    /// The sound thread's headset, while open (`app.rs`, `quick_take`).
    pub fn set_headset(&mut self, h: Option<Headset>) {
        self.headset = h;
    }

    /// The sound thread's list, while open (`app.rs`, `quick_take`).
    pub fn set_sinks(&mut self, sinks: Vec<Sink>) {
        self.sinks = sinks;
    }

    /// A re-read of the backlight: its level now; Gone: the device went, and its row with it;
    /// Unreadable (a transient sysfs error): the last level stands. Within
    /// SETTLE of a quiet window, a level that differs from the one sent is not taken yet
    /// (brightnessctl may not have written it): the last re-read, at SETTLE, is.
    pub fn set_backlight(&mut self, read: Reread) {
        match (read, self.backlight.as_mut()) {
            (Reread::Level(p), Some(b)) if self.brightness_settle.is_some() && p != b.percent => {}
            (Reread::Level(p), Some(b)) => {
                b.percent = p;
                self.brightness_settle = None;
            }
            (Reread::Gone, _) => self.backlight = None,
            (Reread::Level(_), None) | (Reread::Unreadable, _) => {}
        }
    }

    /// The keyboard backlight read at open (`app.rs`, `quick_toggle`); None hides its row.
    pub fn set_kbd(&mut self, k: Option<Kbd>) {
        self.kbd = k;
    }

    /// A re-read of the keyboard backlight, as `set_backlight`'s: Gone drops the row, Unreadable
    /// keeps the last level, a level that differs from the one sent waits for SETTLE.
    pub fn set_kbd_reread(&mut self, read: KbdReread) {
        match (read, self.kbd.as_mut()) {
            (KbdReread::Level(l), Some(k)) if self.kbd_settle.is_some() && l != k.level => {}
            (KbdReread::Level(l), Some(k)) => {
                k.level = l.min(k.max);
                self.kbd_settle = None;
            }
            (KbdReread::Gone, _) => self.kbd = None,
            (KbdReread::Level(_), None) | (KbdReread::Unreadable, _) => {}
        }
    }

    /// Airplane mode, read at open and TOGGLE_REREAD after a radio command (`app.rs`); None hides
    /// its row (no radio left, or `[quick] airplane = false`).
    pub fn set_airplane(&mut self, a: Option<Airplane>) {
        self.airplane = a;
    }

    /// A re-read of a toggle's state.
    pub fn set_toggle(&mut self, t: Toggle, on: Option<bool>) {
        self.toggles[t.index()] = on;
    }
}
