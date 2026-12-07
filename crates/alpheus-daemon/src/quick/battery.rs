//! The quick panel's Battery row: UPower's charge limit as one line of text, and (below) the detail
//! behind it.
//!
//! The row shows when UPower reports a present laptop battery that can be limited (`PowerState::limit`
//! is `Some`); the key `[battery] charge_limit` only decides whether the detail offers its button.
//! Pure: what a key or a click asks for goes back as a `QuickAction`, and the wiring (`app.rs`) acts.
//!
//! Never:
//! - write or create a file, or make a raw system call (guardrail
//!   `the_quick_model_and_its_state_reader_only_read`);
//! - run a command or start a thread (guardrail `the_tray_spawns_no_thread`, through its
//!   `NO_THREAD_NOR_COMMAND` list), or arm a timer (the table of timer and thread tokens in
//!   `nothing_resident_while_the_launcher_is_closed`);
//! - read a clock or a file;
//! - panic (guardrail `the_quick_panel_has_no_panicking_path`).
//!
//! See: docs/features/quick-settings.md and docs/decisions.md ("The charge limit goes through UPower,
//! and alpheus reasserts it at start").

use crate::grid::{Grid, Style};
use crate::quick::{Live, Quick, text_row};
use crate::segments::BATTERY_FULL;
use crate::system::ChargeLimit;

/// The row's state column: the limit's end threshold, the one-shot's `100 %`, or no limit. The
/// one-shot is checked first: it holds the limit off (`limited` is false) or, in the instant before
/// UPower answers, still on.
pub fn row_text(l: &ChargeLimit) -> String {
    if l.one_shot {
        "Charging to 100 %".into()
    } else if l.limited {
        match l.end {
            Some(end) => format!("Limited to {end} %"),
            None => "Limited".into(),
        }
    } else {
        "No limit".into()
    }
}

/// Whether the row shows: a present laptop battery that UPower can limit, read by the bar's feed.
pub fn shows(live: &Live) -> bool {
    live.battery.is_some_and(|p| p.laptop.is_some() && p.limit.is_some())
}

/// The row: `Battery`, then `{row_text} ›` on the right, as the power profile's.
pub(super) fn draw_row(g: &mut Grid, live: &Live, _: &Quick, selected: bool) {
    if let Some(l) = live.battery.and_then(|p| p.limit) {
        text_row(g, Some(BATTERY_FULL), "Battery", &format!("{} ›", row_text(&l)), Style::NORMAL, selected);
    }
}

#[cfg(test)]
mod tests;
