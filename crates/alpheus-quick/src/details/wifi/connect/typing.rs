//! The Wi-Fi password field's keys, and the password handed to the wiring once sent.
//!
//! Never: format the password, a key or the field with `Debug`, run a command, panic. Same
//! guardrails as `wifi/mod.rs`.

use crate::details::wifi::Wifi;
use crate::details::wifi::secret::Secret;
use crate::panel::quick_action::QuickAction;
use alpheus_common::radios::quick_argv::{WifiEnter, wifi_enter_argv};
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_surface::keys::key::Key;
use std::time::Instant;

impl Wifi {
    /// The open field's secret, for the wiring to hand to nmcli (`quick_spawn_secret` in `app.rs`).
    pub fn password(&self) -> Option<&Secret> {
        self.field.as_ref().map(|f| &f.secret)
    }

    /// The wiring handed the password over (or could not): the field closes, its buffer wiped.
    pub fn password_sent(&mut self) {
        self.close_field();
    }

    /// Keys while the field is open: characters, Backspace, Ctrl+U edit; Enter sends; Escape closes
    /// the field (the detail stays); ↑ ↓ Home End close it and move.
    pub(super) fn field_key(&mut self, config: &QuickConfig, k: Key, now: Instant) -> QuickAction {
        let Some(f) = self.field.as_mut() else { return QuickAction::Nothing };
        match k {
            Key::Char(c) => {
                if !f.secret.push(c) {
                    f.overflow = true;
                }
                QuickAction::Redraw
            }
            Key::Backspace => {
                if f.secret.pop() {
                    QuickAction::Redraw
                } else {
                    QuickAction::Nothing
                }
            }
            Key::CtrlU => {
                f.secret.wipe();
                f.overflow = false;
                QuickAction::Redraw
            }
            Key::Enter => self.send_password(now),
            Key::Escape => {
                self.close_field();
                QuickAction::Redraw
            }
            Key::Up | Key::Down | Key::CtrlP | Key::CtrlN | Key::Home | Key::End => {
                self.close_field();
                self.key(config, k, now)
            }
            _ => QuickAction::Nothing,
        }
    }

    /// Enter in the field: `nmcli --ask device wifi connect <ssid>`, the password for its standard
    /// input (`QuickAction::RunSecret`); refused empty, after an overflow, or while an attempt runs.
    fn send_password(&mut self, now: Instant) -> QuickAction {
        let Some(f) = &self.field else { return QuickAction::Nothing };
        if f.overflow || f.secret.is_empty() || self.attempt.is_some() {
            return QuickAction::Nothing;
        }
        let Ok(ssid) = std::str::from_utf8(&f.ap.ssid) else { return QuickAction::Nothing };
        let argv = wifi_enter_argv(WifiEnter::Secured { ssid });
        let target = f.ap.ssid.clone();
        self.begin(&target, true, now);
        QuickAction::RunSecret { argv, what: "wifi connect (password)".into() }
    }
}
