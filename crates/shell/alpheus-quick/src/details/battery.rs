//! The quick panel's Battery row and its detail: UPower's charge limit as one line, and the button behind it.
//!
//! Never: write or create a file, run a command, start a thread, arm a timer, read a clock or a file, or
//! panic; what a key or a click asks for goes back as a `QuickAction`, and `quick/app/mod.rs` acts.
//! See: docs/features/quick-settings.md, docs/decisions.md ("The charge limit goes through UPower, and
//! alpheus reasserts it at start")

use crate::layout::draw::text_row;
use crate::layout::line::Line;
use crate::panel::live::Live;
use crate::panel::quick::Quick;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::battery::{format_duration, format_rate};
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_ipc::wire::battery::BatteryBody;
use alpheus_ipc::wire::battery::info::BatteryInfo;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::power::battery::BATTERY_FULL;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::charge_limit::ChargeLimit;
use alpheus_vocab::power::power_state::PowerState;

/// The open detail's own state: the only line that can be selected is the button.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatteryDetail {
    pub open: bool,
}

/// The row's state column: the limit's end threshold, the one-shot's `100 %`, or no limit. The
/// one-shot is checked first: it holds the limit off (`limited` is false) or, in the instant before
/// UPower answers, still on.
pub(super) fn row_text(l: &ChargeLimit) -> String {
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
pub(crate) fn shows(live: &Live) -> bool {
    live.battery.is_some_and(|p| p.laptop.is_some() && p.limit.is_some())
}

/// The row: `Battery`, then `{row_text} ›` on the right, as the power profile's.
pub(crate) fn draw_row(g: &mut Grid, live: &Live, _: &Quick, selected: bool) {
    if let Some(l) = live.battery.and_then(|p| p.limit) {
        text_row(g, Some(BATTERY_FULL), "Battery", &format!("{} ›", row_text(&l)), Style::NORMAL, selected);
    }
}

/// The button's label, or None when there is none: `Keep the limit` during the one-shot; `Charge to
/// 100 % until unplugged` with `charge_limit = true`, the limit on and the laptop on mains (on battery
/// a full charge means nothing). Without the key nothing in the detail asks for a change.
pub(super) fn button(live: &Live) -> Option<&'static str> {
    button_of(live.battery, live.charge_limit)
}

/// `button`'s rule on its two inputs, shared with the control center's answer (`battery_body`).
pub(crate) fn button_of(power: Option<&PowerState>, charge_limit: Option<bool>) -> Option<&'static str> {
    if charge_limit != Some(true) {
        return None;
    }
    let p = power?;
    let l = p.limit?;
    if l.one_shot {
        Some("Keep the limit")
    } else if l.limited && p.on_mains == Some(true) {
        Some("Charge to 100 % until unplugged")
    } else {
        None
    }
}

/// What the control center is told: `Off` unless a laptop battery that UPower can limit; the thresholds
/// only when both are known; `can_one_shot` is the panel's button rule, so the two never disagree.
pub fn battery_body(bar: Option<&PowerState>, charge_limit: Option<bool>) -> BatteryBody {
    let Some(p) = bar.filter(|p| p.laptop.is_some()) else { return BatteryBody::Off };
    let Some(l) = p.limit else { return BatteryBody::Off };
    BatteryBody::On(BatteryInfo {
        limit: l.start.zip(l.end),
        one_shot: l.one_shot,
        can_one_shot: button_of(bar, charge_limit).is_some(),
        health: l.health,
        cycles: l.cycles,
        on_mains: p.on_mains,
    })
}

impl BatteryDetail {
    pub fn open(&mut self) {
        self.open = true;
    }

    /// The header, a separator, then the lines that show.
    pub fn lines(&self, live: &Live) -> Vec<Line> {
        let l = live.battery.and_then(|p| p.limit);
        let mut v = vec![Line::BatteryHeader, Line::Separator];
        if live.battery.is_some_and(|p| p.rate_dw.is_some() || p.time_left_s.is_some()) {
            v.push(Line::BatteryPower);
        }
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
        let Some(p) = live.battery else { return };
        let Some(l) = p.limit else { return };
        match line {
            Line::BatteryHeader => text_row(g, None, "‹ Battery", &row_text(&l), Style::MUTED, false),
            Line::BatteryPower => {
                if let Some(right) = power_text(p) {
                    text_row(g, None, "Power", &right, Style::NORMAL, false);
                }
            }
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

/// The Power line's right column: wattage and/or estimated remaining time (`12.4 W · 3h 20m left`).
pub(super) fn power_text(p: &PowerState) -> Option<String> {
    let rate = p.rate_dw.map(format_rate);
    let time = p.time_left_s.map(|secs| {
        let suffix = match p.laptop.map(|b| b.charge) {
            Some(Charge::Charging) => " to full",
            Some(Charge::Discharging) => " left",
            _ => "",
        };
        format!("{}{suffix}", format_duration(secs))
    });
    match (rate, time) {
        (Some(r), Some(t)) => Some(format!("{r} · {t}")),
        (Some(r), None) => Some(r),
        (None, Some(t)) => Some(t),
        (None, None) => None,
    }
}

/// The button pressed: the opposite of the one-shot's state, when there is a button.
fn pressed(live: &Live) -> QuickAction {
    match (button(live), live.battery.and_then(|p| p.limit)) {
        (Some(_), Some(l)) => QuickAction::ChargeLimit(!l.one_shot),
        _ => QuickAction::Nothing,
    }
}
