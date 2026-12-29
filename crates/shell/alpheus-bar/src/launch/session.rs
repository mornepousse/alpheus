//! `Session`, the entries the quick panel and the power menu share.
//!
//! The quick panel's session row and the ⏻ power menu show the same four (lock, log out, reboot and power
//! off): their glyph, their words and their `[quick]` command.
//! `[quick]` command.
//! Pure: nothing here runs a command or arms a timer; the reboot and power-off question is
//! `confirm.rs`.
//!
//! Never:
//! - run a command or arm a timer: the panel and the menu do that, each with its own
//!   (`the_quick_panel_has_no_panicking_path` covers this file, and
//!   `every_power_menu_activation_is_a_configured_session` pins what may be run).
//!
//! See: docs/features/power.md, docs/features/quick-settings.md ("Reboot and power off"),
//! docs/configuration.md (`[quick]`'s four commands).

use alpheus_common::exec::argv::Argv;
use alpheus_config::panels::quick_config::QuickConfig;

// The session glyphs: Nerd Font Material Design icons, and the power symbol.
pub const LOCK: char = '\u{f033e}';
pub const LOGOUT: char = '\u{f0343}';
pub const REBOOT: char = '\u{f0709}';
use crate::layout::icons::POWER;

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

    /// Its configured command; None: the entry is not shown.
    pub fn command(self, c: &QuickConfig) -> Option<&Argv> {
        match self {
            Session::Lock => c.lock.as_ref(),
            Session::Logout => c.logout.as_ref(),
            Session::Reboot => c.reboot.as_ref(),
            Session::Poweroff => c.poweroff.as_ref(),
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
    Session::ALL.into_iter().filter(|s| s.command(c).is_some()).collect()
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
