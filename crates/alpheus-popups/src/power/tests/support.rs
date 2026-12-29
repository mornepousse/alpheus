//! What the power menu's tests share: configurations, rows read back and the confirming press.

use crate::power::{menu::Power, power_action::PowerAction, power_entry::PowerEntry};
use alpheus_bar::{launch::confirm::CONFIRM_AFTER, widgets::boxed::Boxed};
use alpheus_config::{bar::bar_config::BarConfig, panels::quick_config::PowerEntryConfig};
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// All four commands set (Log out is empty by default).
pub(super) fn all_four_commands_set() -> BarConfig {
    let mut c = BarConfig::default();
    c.quick.logout = Some(alpheus_common::exec::argv::Argv::fixed(&["fake-logout"]));
    c
}

/// The text of each row, without its trailing blanks nor its capsule's digit (no label of
/// these tests ends with a digit).
pub(super) fn row_texts(b: &Boxed) -> Vec<String> {
    b.rows.iter().map(|g| g.text().trim_end().trim_end_matches(|c: char| c.is_ascii_digit()).trim_end().to_string()).collect()
}

/// The rows' entries, top to bottom.
pub(super) fn entries(p: &Power) -> Vec<PowerEntry> {
    p.rows.iter().map(|r| r.entry).collect()
}

/// A user row named `name` running `fake-<name>`, asking first when `confirm`.
pub(super) fn user(name: &str, confirm: bool) -> PowerEntryConfig {
    PowerEntryConfig {
        name: name.into(),
        icon: None,
        run: alpheus_common::exec::argv::Argv::new(vec![format!("fake-{name}")]).unwrap(),
        confirm,
        countdown: None,
    }
}

/// The default `[quick]` rows and the user rows `entry`.
pub(super) fn with_rows(entry: Vec<PowerEntryConfig>) -> BarConfig {
    let mut c = BarConfig::default();
    c.power.entry = entry;
    c
}

/// A digit key, pressed (not held).
pub(super) fn digit(p: &mut Power, d: char, at: Instant) -> PowerAction {
    p.key(Key::Char(d), false, at)
}

/// The default rows with a global countdown of `secs`.
pub(super) fn counting(secs: u8) -> BarConfig {
    let mut c = BarConfig::default();
    c.power.countdown = secs;
    c
}

pub(super) const SECOND: Duration = Duration::from_secs(1);

/// Power off asked by `3`, then confirmed by `3` at `t + CONFIRM_AFTER`: the answer of the
/// confirming press, and the instant it came.
pub(super) fn confirm_power_off(p: &mut Power, t: Instant) -> (PowerAction, Instant) {
    assert_eq!(digit(p, '3', t), PowerAction::Redraw, "asked");
    let at = t + CONFIRM_AFTER;
    (digit(p, '3', at), at)
}
