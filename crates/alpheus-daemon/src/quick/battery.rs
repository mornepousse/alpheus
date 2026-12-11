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

use crate::actions::Button;
use crate::features::battery::BATTERY_FULL;
use crate::features::battery::ChargeLimit;
use crate::grid::{Grid, Style};
use crate::keys::Key;
use crate::quick::{Line, Live, Quick, QuickAction, text_row};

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

/// The button's label, or None when there is none: `Keep the limit` during the one-shot; `Charge to
/// 100 % until unplugged` with `charge_limit = true`, the limit on and the laptop on mains (on battery
/// a full charge means nothing). Without the key nothing in the detail asks for a change.
pub fn button(live: &Live) -> Option<&'static str> {
    if live.charge_limit != Some(true) {
        return None;
    }
    let p = live.battery?;
    let l = p.limit?;
    if l.one_shot {
        Some("Keep the limit")
    } else if l.limited && p.on_mains == Some(true) {
        Some("Charge to 100 % until unplugged")
    } else {
        None
    }
}

/// The open detail's own state: the only line that can be selected is the button.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatteryDetail {
    pub open: bool,
}

impl BatteryDetail {
    pub fn open(&mut self) {
        self.open = true;
    }

    /// The header, a separator, then the lines that show.
    pub fn lines(&self, live: &Live) -> Vec<Line> {
        let l = live.battery.and_then(|p| p.limit);
        let mut v = vec![Line::BatteryHeader, Line::Separator];
        if l.is_some_and(|l| l.health.is_some()) {
            v.push(Line::BatteryHealth);
        }
        // The end threshold is the limit; a start alone would read as a cap.
        if l.is_some_and(|l| l.end.is_some()) {
            v.push(Line::BatteryLimit);
        }
        if button(live).is_some() {
            v.push(Line::BatteryButton);
        }
        v
    }

    /// Enter presses the button; Esc and ← go back; the rest does nothing.
    pub fn key(&mut self, live: &Live, k: Key) -> QuickAction {
        match k {
            Key::Escape | Key::Left => {
                self.open = false;
                QuickAction::Redraw
            }
            Key::Enter => pressed(live),
            _ => QuickAction::Nothing,
        }
    }

    /// A left press: the header goes back, the button asks. The right button does nothing.
    pub fn press(&mut self, live: &Live, line: Line, b: Button) -> QuickAction {
        match (line, b) {
            (Line::BatteryHeader, Button::Left) => {
                self.open = false;
                QuickAction::Redraw
            }
            (Line::BatteryButton, Button::Left) => pressed(live),
            _ => QuickAction::Nothing,
        }
    }

    /// One line as drawn.
    pub fn draw(&self, g: &mut Grid, live: &Live, line: Line) {
        let Some(l) = live.battery.and_then(|p| p.limit) else { return };
        match line {
            Line::BatteryHeader => text_row(g, None, "‹ Battery", &row_text(&l), Style::MUTED, false),
            Line::BatteryHealth => {
                let Some(h) = l.health else { return };
                let right = match l.cycles {
                    Some(n) => format!("{h} %  ({n} cycles)"),
                    None => format!("{h} %"),
                };
                text_row(g, None, "Health", &right, Style::NORMAL, false);
            }
            Line::BatteryLimit => {
                let right = match (l.start, l.end) {
                    (Some(start), Some(end)) => format!("{start} – {end} %"),
                    (None, Some(end)) => format!("{end} %"),
                    (_, None) => return,
                };
                text_row(g, None, "Limit", &right, Style::NORMAL, false);
            }
            Line::BatteryButton => {
                if let Some(label) = button(live) {
                    text_row(g, None, label, "", Style::NORMAL, true);
                }
            }
            _ => {}
        }
    }
}

/// The button pressed: the opposite of the one-shot's state, when there is a button.
fn pressed(live: &Live) -> QuickAction {
    match (button(live), live.battery.and_then(|p| p.limit)) {
        (Some(_), Some(l)) => QuickAction::ChargeLimit(!l.one_shot),
        _ => QuickAction::Nothing,
    }
}

#[cfg(test)]
mod tests;
