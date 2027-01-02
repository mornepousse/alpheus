//! The battery's chip, the peripherals' and their tooltip: the laptop's charge, and apart from it
//! the devices'.
//!
//! The peripherals are those under `[battery]`.
//!
//! Never: tell in the tooltip more than the chips draw (a peripheral's kind, never its name); log; panic.
//! See: docs/features/bar.md, docs/decisions.md ("A tooltip spells out only what the bar draws")

use crate::input::tooltips::{JOIN, unavailable};
use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::piece::{Piece, piece};
use crate::layout::segment::Segment;
use crate::layout::segments::{down_figure, glyphs::KEYBOARD, icon_style, module_segment, text_style};
use crate::state::bar::Bar;
use crate::state::feed::Feed;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::{bar::module_id::ModuleId, modules::battery_config::BatteryConfig, modules::battery_visibility::BatteryVisibility};
use alpheus_vocab::power::battery::{BATTERY_FULL, Battery};
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;

/// Below this, a battery is low (warn tint).
const LOW: u8 = 20;
/// Below this a battery is critical (error), below LOW only low (warn).
pub(super) const CRITICAL: u8 = 10;

/// By tens (index = (percent + 5) / 10): outline, 10 … 90, full.
const BATTERY: [char; 11] = [
    '\u{f008e}', // md-battery_outline
    '\u{f007a}', // md-battery_10
    '\u{f007b}', // md-battery_20
    '\u{f007c}', // md-battery_30
    '\u{f007d}', // md-battery_40
    '\u{f007e}', // md-battery_50
    '\u{f007f}', // md-battery_60
    '\u{f0080}', // md-battery_70
    '\u{f0081}', // md-battery_80
    '\u{f0082}', // md-battery_90
    BATTERY_FULL,
];
const BATTERY_CHARGING: [char; 11] = [
    '\u{f089c}', // md-battery_charging_10 (no "charging_0")
    '\u{f089c}', // md-battery_charging_10
    '\u{f0086}', // md-battery_charging_20
    '\u{f0087}', // md-battery_charging_30
    '\u{f0088}', // md-battery_charging_40
    '\u{f089d}', // md-battery_charging_50
    '\u{f0089}', // md-battery_charging_60
    '\u{f089e}', // md-battery_charging_70
    '\u{f008a}', // md-battery_charging_80
    '\u{f008b}', // md-battery_charging_90
    '\u{f0085}', // md-battery_charging_100
];
/// A peripheral of a kind we have no specific icon for: a generic device,
/// distinct from the laptop battery's full icon (checked in the font's post
/// table like the others: advance 600, same as the other Material glyphs
/// here — one cell wide).
pub(super) const DEVICE: char = '\u{f0fb0}'; // md-devices

/// A battery's state tint by its charge: error when critical, warn when low, None otherwise.
fn charge_state(percent: u8) -> Option<Style> {
    if percent < CRITICAL {
        Some(Style::ERROR)
    } else if percent < LOW {
        Some(Style::WARN)
    } else {
        None
    }
}

/// A battery's tint by its charge: its state when there is one, `normal` otherwise.
pub(crate) fn charge_style(percent: u8, normal: Style) -> Style {
    charge_state(percent).unwrap_or(normal)
}
pub(super) fn battery_icon(b: Battery) -> char {
    let i = (usize::from(b.percent.min(100)) + 5) / 10;
    if b.charge == Charge::Charging { BATTERY_CHARGING[i] } else { BATTERY[i] }
}

pub(super) fn peripheral_icon(k: PeripheralKind) -> char {
    match k {
        PeripheralKind::Mouse => '\u{f037d}', // md-mouse
        PeripheralKind::Keyboard => KEYBOARD,
        PeripheralKind::Headset => '\u{f02ce}', // md-headset
        PeripheralKind::Gamepad => '\u{f0296}', // md-gamepad
        PeripheralKind::Other => DEVICE,
    }
}

/// Whether a peripheral is shown under `visibility`, given whether it
/// counts as low.
fn shown(visibility: BatteryVisibility, low: bool) -> bool {
    match visibility {
        BatteryVisibility::Always => true,
        BatteryVisibility::Low => low,
        BatteryVisibility::Never => false,
    }
}

/// The battery's chip, in the block that never moves: the laptop's own, then the devices when
/// `devices` is given (no `peripherals` module is listed). None with neither.
pub(crate) fn chip(feed: &Feed<PowerState>, devices: Option<&BatteryConfig>, mc: ModuleColors) -> Option<Segment> {
    let state = match feed {
        Feed::Waiting => return None,
        Feed::Down => return Some(down_figure(ModuleId::Battery, BATTERY_FULL)),
        Feed::Ready(s) => s,
    };
    let mut pieces = Vec::new();
    if let Some(b) = state.laptop {
        pieces.extend(laptop(b, mc));
    }
    if let Some(config) = devices {
        push_devices(&mut pieces, state, config, mc);
    }
    (!pieces.is_empty()).then(|| module_segment(ModuleId::Battery, pieces))
}

fn laptop(b: Battery, mc: ModuleColors) -> [Piece; 2] {
    // A charging battery never alarms: the accent when no module takes a hue, green when they do,
    // at any level (2026-10-07). Warn and error apply only while discharging.
    let state = match b.charge {
        Charge::Charging if mc == ModuleColors::None => Some(Style::ACCENT),
        Charge::Charging => None,
        _ => charge_state(b.percent),
    };
    [
        piece(format!("{} ", battery_icon(b)), state.unwrap_or_else(|| icon_style(mc, Hue::Green, Style::NORMAL))),
        piece(format!("{:<4}", format!("{}%", b.percent)), state.unwrap_or_else(|| text_style(mc, Hue::Green, Style::NORMAL))),
    ]
}

/// The devices' batteries, by kind; none when none is shown. They come and go, so they are apart
/// from the laptop's.
pub(crate) fn peripherals(feed: &Feed<PowerState>, config: &BatteryConfig, mc: ModuleColors) -> Option<Segment> {
    let Feed::Ready(state) = feed else { return None };
    let mut pieces = Vec::new();
    push_devices(&mut pieces, state, config, mc);
    (!pieces.is_empty()).then(|| module_segment(ModuleId::Peripherals, pieces))
}

fn push_devices(pieces: &mut Vec<Piece>, state: &PowerState, config: &BatteryConfig, mc: ModuleColors) {
    // Every peripheral with a real percentage follows `[battery] peripherals`
    // (default "always", warn when low, error when critical); one with only a coarse `BatteryLevel`
    // (2026-10-05) follows `[battery] coarse` (default "low": hidden
    // except Low or Critical), shown as the bare icon, warn when low: UPower's Low and Critical are one bool here.
    for p in &state.peripherals {
        let space = if pieces.is_empty() { "" } else { " " };
        match p.percent {
            Some(percent) if shown(config.peripherals, percent < LOW) => {
                let state = charge_state(percent);
                pieces.push(piece(
                    format!("{space}{} ", peripheral_icon(p.kind)),
                    state.unwrap_or_else(|| icon_style(mc, Hue::Green, Style::NORMAL)),
                ));
                pieces.push(piece(format!("{percent}%"), state.unwrap_or_else(|| text_style(mc, Hue::Green, Style::NORMAL))));
            }
            None if shown(config.coarse, p.low) => {
                let style = if p.low { Style::WARN } else { icon_style(mc, Hue::Green, Style::NORMAL) };
                pieces.push(piece(format!("{space}{}", peripheral_icon(p.kind)), style));
            }
            // Hidden by its setting (a percentage not shown, a coarse level not shown).
            Some(_) | None => {}
        }
    }
}

/// What a peripheral is, never what it is called.
fn kind(k: PeripheralKind) -> &'static str {
    match k {
        PeripheralKind::Mouse => "Mouse",
        PeripheralKind::Keyboard => "Keyboard",
        PeripheralKind::Headset => "Headset",
        PeripheralKind::Gamepad => "Gamepad",
        PeripheralKind::Other => "Device",
    }
}

/// Formats a power rate in tenths of a watt (`124` → `"12.4 W"`).
pub fn format_rate(dw: u16) -> String {
    format!("{}.{} W", dw / 10, dw % 10)
}

/// Formats an estimated remaining duration in seconds rounded to the nearest minute
/// (`12_000` → `"3h 20m"`, `7_200` → `"2h"`, `2_520` → `"42m"`).
pub fn format_duration(secs: u32) -> String {
    let mins = secs.saturating_add(30) / 60;
    let h = mins / 60;
    let m = mins % 60;
    if h == 0 {
        format!("{m}m")
    } else if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h {m:02}m")
    }
}

/// The laptop's charge and state, then each peripheral the bar draws, by kind, under the same
/// `[battery]` settings.
pub(crate) fn tooltip(bar: &Bar) -> Option<String> {
    let state = match &bar.battery {
        Feed::Waiting => return None,
        Feed::Down => return unavailable("Battery"),
        Feed::Ready(s) => s,
    };
    let config = &bar.config.battery;
    let mut parts = Vec::new();
    if let Some(b) = state.laptop {
        let charge = match b.charge {
            Charge::Charging => ", charging",
            Charge::Discharging => ", discharging",
            Charge::Full => ", full",
            Charge::PendingCharge => ", plugged in",
            Charge::Unknown => "",
        };
        let mut line = format!("Battery {} %{charge}", b.percent);
        if let Some(dw) = state.rate_dw {
            line.push_str(", ");
            line.push_str(&format_rate(dw));
        }
        if let Some(secs) = state.time_left_s {
            line.push_str(", ");
            line.push_str(&format_duration(secs));
        }
        parts.push(line);
    }
    for p in &state.peripherals {
        match p.percent {
            Some(percent) if shown(config.peripherals, percent < LOW) => {
                parts.push(format!("{} {percent} %", kind(p.kind)));
            }
            None if shown(config.coarse, p.low) => {
                parts.push(if p.low { format!("{} low", kind(p.kind)) } else { kind(p.kind).to_string() });
            }
            Some(_) | None => {}
        }
    }
    // Every setting hides what there is: the bar draws nothing either.
    (!parts.is_empty()).then(|| parts.join(JOIN))
}
