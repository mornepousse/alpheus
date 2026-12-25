//! The commands the quick panel's rows ask for, and the reads that go with them.
//!
//! They are a slider's level, airplane mode and the next power profile.
//!
//! Never: run a command (each is handed back as a `QuickAction`), log a command's argv, or panic.
//! Same guardrails as `mod.rs`.

use super::{BAR, BAR_START, SINK, argv, run};
use crate::panel::backlight::Backlight;
use crate::panel::live::Live;
use crate::panel::quick_action::QuickAction;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::radios::quick_argv;
use alpheus_sources::sound::sink::Sink;

/// `wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ N%`: never beyond 100 % from the panel.
pub(super) fn volume_command(n: u8) -> QuickAction {
    QuickAction::Run { argv: argv(&["wpctl", "set-volume", "-l", "1.0", SINK, &format!("{n}%")]), what: format!("volume {n}%") }
}

/// `brightnessctl --class=backlight --device=<name> set N%`.
pub(super) fn brightness_command(b: &Backlight) -> QuickAction {
    let argv = vec![
        "brightnessctl".to_string(),
        "--class=backlight".to_string(),
        format!("--device={}", b.device),
        "set".to_string(),
        format!("{}%", b.percent),
    ];
    QuickAction::Run { argv, what: format!("brightness {}%", b.percent) }
}

/// `brightnessctl set N` on the keyboard's LED (`quick_argv::kbd_argv`).
pub(super) fn kbd_command(k: &Kbd) -> QuickAction {
    QuickAction::Run { argv: quick_argv::kbd_argv(&k.device, k.level), what: format!("keyboard backlight {}", k.level) }
}

/// `rfkill block|unblock wlan bluetooth wwan` (`quick_argv::airplane_argv`).
pub(super) fn airplane_command(block: bool) -> QuickAction {
    QuickAction::Run { argv: quick_argv::airplane_argv(block), what: if block { "airplane on" } else { "airplane off" }.to_string() }
}

/// A command that switches a radio (the Wi-Fi row's `nmcli radio`, the Bluetooth row's or
/// airplane mode's `rfkill`): the airplane mode row reads the radios again after it.
pub(super) fn switches_a_radio(a: &QuickAction) -> bool {
    let QuickAction::Run { argv, .. } = a else { return false };
    match argv.first().map(String::as_str) {
        Some("rfkill") => true,
        Some("nmcli") => argv.get(1).is_some_and(|w| w == "radio"),
        _ => false,
    }
}

/// The percent a press on a slider's bar sets; None off the bar. See docs/decisions.md, "A click
/// on a slider's bar sets the level of the cell".
pub(super) fn bar_value(col: u16) -> Option<u8> {
    if !(BAR_START..BAR_START + BAR).contains(&col) {
        return None;
    }
    // Cell 0 of the bar is 1/22 of the way: 4 %, the last cell 100 %.
    Some(((u32::from(col - BAR_START) + 1) * 100 / u32::from(BAR)) as u8)
}

/// Enter, Space, → or a click on the profile (`by` 1): the next one the daemon offers; ← (`by` -1):
/// the previous one. Both wrap.
pub(super) fn cycle(live: &Live, by: isize) -> QuickAction {
    let Some(p) = live.profile else { return QuickAction::Nothing };
    let Some(active) = p.active else { return QuickAction::Nothing };
    let n = p.offered.len() as isize;
    let next = match p.offered.iter().position(|o| *o == active) {
        Some(i) => p.offered.get((i as isize + by).rem_euclid(n) as usize).copied(),
        None => p.offered.first().copied(),
    };
    match next {
        Some(n) if n != active => run(&["powerprofilesctl", "set", n.name()], &format!("profile {}", n.name())),
        _ => QuickAction::Nothing,
    }
}

/// The sink the outputs detail chooses when it has none of its own: the default, else the first.
pub(super) fn default_sink(sinks: &[Sink]) -> Option<u32> {
    match sinks.iter().find(|s| s.default) {
        Some(s) => Some(s.id),
        None => sinks.first().map(|s| s.id),
    }
}
