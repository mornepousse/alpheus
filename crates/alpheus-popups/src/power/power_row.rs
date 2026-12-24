//! `PowerRow`, one row of the power menu, and the rows a configuration gives.

use crate::power::power_entry::PowerEntry;
use alpheus_bar::{launch::session, layout::grid::text_width};
use alpheus_config::bar::bar_config::BarConfig;

/// The glyph of a user row without an `icon`.
pub const USER_GLYPH: char = '•';

/// One row of the menu, as built from the config at open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerRow {
    pub entry: PowerEntry,
    pub glyph: char,
    pub label: String,
    /// Asks first (Reboot, Power off, a user row with `confirm`).
    pub asks: bool,
    /// The seconds counted before it runs (`Countdown`); 0: it runs at once.
    pub countdown: u8,
}

impl PowerRow {
    /// The question while it waits for its second activation, drawn in warn: "󰜉 Reboot? ⏎".
    pub(super) fn question(&self) -> String {
        format!("{} {}? ⏎", self.glyph, self.label)
    }

    /// Its countdown's line with `left` seconds to go, drawn in warn: "⏻ Power off in 5 s · Esc".
    pub(super) fn countdown_line(&self, left: u8) -> String {
        format!("{} {} in {} s · Esc", self.glyph, self.label, left)
    }

    /// The cells its longest text takes: the glyph, a space and the label; its question when it
    /// asks; its countdown's line ("⏻ Power off in 30 s · Esc") when it has one.
    pub(super) fn text_cells(&self) -> u16 {
        let mut cells = text_width(&format!("{} {}", self.glyph, self.label));
        if self.asks {
            cells = cells.max(text_width(&self.question()));
        }
        if self.countdown > 0 {
            cells = cells.max(text_width(&self.countdown_line(self.countdown)));
        }
        cells
    }
}

/// The rows of the menu: the fixed ones whose `[quick]` command is set (unless `builtins` is
/// false), then the user rows in file order.
pub fn rows(c: &BarConfig) -> Vec<PowerRow> {
    let p = &c.power;
    let fixed = if p.builtins { session::configured(&c.quick) } else { Vec::new() };
    let fixed = fixed.into_iter().map(|s| PowerRow {
        entry: PowerEntry::Session(s),
        glyph: s.glyph(),
        label: s.prompt().to_string(),
        asks: s.asks(),
        countdown: if s.asks() { p.countdown } else { 0 },
    });
    let user = p.entry.iter().enumerate().map(|(i, e)| PowerRow {
        entry: PowerEntry::User(i),
        glyph: e.icon.as_deref().and_then(|s| s.chars().next()).unwrap_or(USER_GLYPH),
        label: e.name.clone(),
        asks: e.confirm,
        countdown: e.countdown.unwrap_or(if e.confirm { p.countdown } else { 0 }),
    });
    fixed.chain(user).collect()
}
