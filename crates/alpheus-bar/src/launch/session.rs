//! The session entries shared by the quick panel's session row and the ⏻ power menu: lock, log out, reboot and power off — their glyph, their words and their `[quick]` command
//! — and the reboot and power-off question: asked by a first activation, confirmed by a second
//! within CONFIRM, never before CONFIRM_AFTER. Pure: nothing here runs a command or arms a timer.
//!
//! Never:
//! - run a command or arm a timer: the panel and the menu do that, each with its own
//!   (`the_quick_panel_has_no_panicking_path` covers this file, and
//!   `every_power_menu_activation_is_a_configured_session` pins what may be run);
//! - confirm too early or too late: a second activation counts only from `CONFIRM_AFTER` and until
//!   `CONFIRM`, so a double click and a held Enter never reboot (docs/decisions.md, "Reboot and
//!   power off ask first, and a second activation confirms from 0.4 s to 3 s").
//!
//! See: docs/features/power.md, docs/features/quick-settings.md ("Reboot and power off"),
//! docs/configuration.md (`[quick]`'s four commands).

use alpheus_config::config::QuickConfig;
use std::time::{Duration, Instant};

// The session glyphs: Nerd Font Material Design icons, and the power symbol.
pub const LOCK: char = '\u{f033e}';
pub const LOGOUT: char = '\u{f0343}';
pub const REBOOT: char = '\u{f0709}';
pub use crate::layout::icons::POWER;
/// How long "Reboot? ⏎" waits for its second activation.
pub const CONFIRM: Duration = Duration::from_secs(3);
/// The second activation counts only this long after the question showed (2026-10-11): a
/// double click or a double Enter never confirms.
pub const CONFIRM_AFTER: Duration = Duration::from_millis(400);

/// A session entry, in the order the quick panel's buttons and the power menu's rows show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    Lock,
    Logout,
    Reboot,
    Poweroff,
}

impl Session {
    pub const ALL: [Session; 4] = [Session::Lock, Session::Logout, Session::Reboot, Session::Poweroff];

    /// Its configured command; empty: the entry is not shown.
    pub fn command(self, c: &QuickConfig) -> &[String] {
        match self {
            Session::Lock => &c.lock,
            Session::Logout => &c.logout,
            Session::Reboot => &c.reboot,
            Session::Poweroff => &c.poweroff,
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Session::Lock => LOCK,
            Session::Logout => LOGOUT,
            Session::Reboot => REBOOT,
            Session::Poweroff => POWER,
        }
    }

    /// Its label in the power menu, and the question's word.
    pub fn prompt(self) -> &'static str {
        match self {
            Session::Lock => "Lock",
            Session::Logout => "Log out",
            Session::Reboot => "Reboot",
            Session::Poweroff => "Power off",
        }
    }

    /// The question while it waits for its second activation, drawn in warn: "󰜉 Reboot? ⏎".
    pub fn question(self) -> String {
        format!("{} {}? ⏎", self.glyph(), self.prompt())
    }

    /// Reboot and power off ask once more first.
    pub fn asks(self) -> bool {
        matches!(self, Session::Reboot | Session::Poweroff)
    }

    /// In the log: "quick: power off", "power: power off".
    pub fn word(self) -> &'static str {
        match self {
            Session::Lock => "lock",
            Session::Logout => "log out",
            Session::Reboot => "reboot",
            Session::Poweroff => "power off",
        }
    }

    /// Its key in `[quick]`: the power menu's "shown" log line names its entries by it.
    pub fn setting(self) -> &'static str {
        match self {
            Session::Lock => "lock",
            Session::Logout => "logout",
            Session::Reboot => "reboot",
            Session::Poweroff => "poweroff",
        }
    }
}

/// The entries whose command is set, in `Session::ALL`'s order: the quick panel's buttons, the
/// power menu's rows.
pub fn configured(c: &QuickConfig) -> Vec<Session> {
    Session::ALL.into_iter().filter(|s| !s.command(c).is_empty()).collect()
}

/// Whether any entry has a command: `!configured(c).is_empty()` without building the list (the bar
/// asks at every layout).
pub fn any_configured(c: &QuickConfig) -> bool {
    c.any_session_command()
}

/// The quick panel's buttons: `configured`, none when `[power] builtins` is false (the menu hides
/// its four fixed rows the same way; `[[power.entry]]` rows live in the menu only).
pub fn panel_buttons(c: &QuickConfig, builtins: bool) -> Vec<Session> {
    if builtins { configured(c) } else { Vec::new() }
}

/// `!panel_buttons(c, builtins).is_empty()` without building the list.
pub fn any_panel_button(c: &QuickConfig, builtins: bool) -> bool {
    builtins && any_configured(c)
}

/// What an activation of an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// Run its command now: lock and log out at once, reboot and power off on the confirming one.
    Run,
    /// The question shows (or shows again): the entry asks first.
    Ask,
    /// Too soon after the question (a double click, a double Enter): nothing; the question stays.
    Wait,
}

/// An activation of `s` at `now`, `question` the one pending ("Reboot? ⏎" until that instant):
/// lock and log out run at once; reboot and power off ask (`ask`).
pub fn activate(question: &mut Option<(Session, Instant)>, s: Session, now: Instant) -> Activation {
    if !s.asks() {
        *question = None;
        return Activation::Run;
    }
    ask(question, s, now)
}

/// A question `q` at `now`, `question` the one pending until that instant: asked on a first
/// activation, answered on a second within CONFIRM, one inside CONFIRM_AFTER ignored. Another
/// question, or an expired one, never answers it: `q` asks its own.
pub fn ask<Q: PartialEq + Clone>(question: &mut Option<(Q, Instant)>, q: Q, now: Instant) -> Activation {
    match question {
        Some((c, until)) if *c == q && now < *until && until.saturating_duration_since(now) > CONFIRM - CONFIRM_AFTER => Activation::Wait,
        Some((c, until)) if *c == q && now < *until => {
            *question = None;
            Activation::Run
        }
        _ => {
            *question = Some((q, now + CONFIRM));
            Activation::Ask
        }
    }
}

/// At `now`: what waits until an instant (a question, a list's `failed` mark) gone once that passed;
/// true when it just went (its row redrawn).
pub fn expire<Q>(question: &mut Option<(Q, Instant)>, now: Instant) -> bool {
    if question.as_ref().is_some_and(|(_, at)| *at <= now) {
        *question = None;
        true
    } else {
        false
    }
}
