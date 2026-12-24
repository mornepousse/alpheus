//! `ModeSetting`, `mode` in theme.toml, and the mode in effect once the portal has answered.

use crate::theme::mode::Mode;

/// `mode` in theme.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeSetting {
    /// Follow the desktop (the portal's `color-scheme`).
    Auto,
    Dark,
    Light,
}

impl ModeSetting {
    /// Every mode, in the Theme tab's order.
    pub const ALL: [ModeSetting; 3] = [ModeSetting::Auto, ModeSetting::Dark, ModeSetting::Light];

    /// Its value in theme.toml.
    pub fn name(self) -> &'static str {
        match self {
            ModeSetting::Auto => "auto",
            ModeSetting::Dark => "dark",
            ModeSetting::Light => "light",
        }
    }

    /// The mode theme.toml names `name` (exact, lower case), None otherwise.
    pub fn from_name(name: &str) -> Option<ModeSetting> {
        ModeSetting::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// The portal's color-scheme value: 1 → Dark, 2 → Light, anything else
/// (0 = no preference) → Dark.
pub fn portal_mode(value: u32) -> Mode {
    match value {
        2 => Mode::Light,
        _ => Mode::Dark,
    }
}

/// The mode actually in effect: Dark/Light as set, Auto → `portal`
/// (None = no portal → Dark).
pub fn effective_mode(setting: ModeSetting, portal: Option<Mode>) -> Mode {
    match setting {
        ModeSetting::Dark => Mode::Dark,
        ModeSetting::Light => Mode::Light,
        ModeSetting::Auto => portal.unwrap_or(Mode::Dark),
    }
}
