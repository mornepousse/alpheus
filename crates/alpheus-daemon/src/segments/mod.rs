//! The cells of each system module: volume, network, Bluetooth, the resources, the tray,
//! and the small blocks beside them (the bell, the privacy indicators, the Shield glyph, the
//! failed-units count, the timer chip, the keyboard layout, the power button).
//!
//! One function per module, each answering None when it has nothing to show — waiting for its first
//! reading, or nothing to report. A source that is down shows its icon and then `–`, so a module
//! never disappears because a service went away. The whole segment is one click zone, except the
//! tray's, which has one per icon. The hue a module wears comes from `modules::MODULES`, and how
//! much of it is worn from `module_colors`; a state (a low battery, a hot sensor, a muted sink)
//! wins over the hue.
//!
//! Never:
//! - draw a figure the state does not hold: every number comes from `state::Bar`, never from a
//!   reading made here;
//! - lose a state to a hue: the `withhold_hue` segments (the Shield's green, the failed count's
//!   error colour) and the state colours are pinned by the themes tests
//!   (`every_preset_is_legible_in_both_modes` keeps every one of them legible);
//! - name a colour: a piece carries a role or a hue of the theme.
//!
//! See: docs/features/bar.md (what each module draws), docs/features/themes.md (the hues and what
//! `module_colors` does), docs/decisions.md ("A source that is down is not a state").

use crate::grid::{Hue, Style, Target, truncate};
use crate::icons::POWER;
use crate::layout::{Piece, Segment, piece};
use crate::state::{Failed, Feed};
use alpheus_common::theme::settings::ModuleColors;
use alpheus_compositor::compositor::CompositorState;
use alpheus_config::config::{BarConfig, KeyboardConfig, ModuleId, Passive, ResourceItem, TrayConfig};
use alpheus_session_bus::session_bus::Status;
use alpheus_session_bus::session_bus::icons::{Icon, TrayIcon};
use alpheus_sources::system::{BtState, Link, NetState, Reach, Resources, SoundState};
use alpheus_vocab::vocab::{CAMERA, ChipLook, MIC, MediaView, NotifyView, SCREEN, TimerChip};

// Material Design glyphs of the Nerd Font, checked by name in the post table
// of JetBrainsMonoNerdFontMono-Regular.ttf (3.4.0).
pub const VOLUME_HIGH: char = '\u{f057e}'; // md-volume_high
pub const VOLUME_MEDIUM: char = '\u{f0580}'; // md-volume_medium
pub const VOLUME_LOW: char = '\u{f057f}'; // md-volume_low
pub const VOLUME_OFF: char = '\u{f0581}'; // md-volume_off (crossed out)
pub const WIFI: char = '\u{f05a9}'; // md-wifi
pub const ETHERNET: char = '\u{f0200}'; // md-ethernet
/// Down: a neutral link icon, never Wi-Fi-specific (a wired machine has no
/// radio to show while the source hasn't said which link it has).
pub const NETWORK_DOWN: char = '\u{f0317}'; // md-lan
pub const VPN: char = '\u{f0582}'; // md-vpn
pub const NETWORK_OTHER: char = '\u{f059f}'; // md-web
pub const OFFLINE: char = '\u{f0c9b}'; // md-network_off
pub const BLUETOOTH: char = '\u{f00af}'; // md-bluetooth
pub const BLUETOOTH_CONNECTED: char = '\u{f00b1}'; // md-bluetooth_connect
/// The launcher's button, left of the workspaces.
pub const LAUNCHER: char = '\u{f0349}'; // md-magnify
/// The media module: the bar's mark, the popup's buttons.
pub const PLAY: char = '\u{f040a}'; // md-play
pub const PAUSE: char = '\u{f03e4}'; // md-pause
pub const SKIP_PREVIOUS: char = '\u{f04ae}'; // md-skip_previous
pub const SKIP_NEXT: char = '\u{f04ad}'; // md-skip_next
/// The Shield module's glyph: on while the mode is on, nothing drawn off.
pub const SHIELD: char = '\u{f0498}'; // md-shield
/// The notifications bell, checked in the 3.4.0 post table.
pub const BELL: char = '\u{f009a}'; // md-bell
pub const BELL_OFF: char = '\u{f009b}'; // md-bell_off (crossed)
/// The keyboard module, and a keyboard among the peripherals.
pub const KEYBOARD: char = '\u{f030c}'; // md-keyboard
/// The failed-units count.
pub const FAILED: char = '\u{f0026}'; // md-alert
/// The most unread notifications the bell counts; beyond, "99+".
pub const UNREAD_MAX: u16 = 99;

/// Longest Bluetooth device name, in cells (then "…").
pub const DEVICE_MAX: u16 = 16;

/// A module's icon: its fixed hue when `module_colors` is `icons` or `full`,
/// `base` otherwise. Only for a module in its normal state: warn, error and the dimmed states
/// never go through here.
pub(crate) fn icon_style(mc: ModuleColors, hue: Hue, base: Style) -> Style {
    if mc == ModuleColors::None { base } else { Style::hue(hue) }
}

/// A module's text: its hue only under `module_colors = "full"` or `"pills"`, `base` otherwise. The
/// grid of `pills` is the grid of `full`: the block styles' painter puts the hue behind the text and
/// picks the text's colour by contrast; `flat` and `underline` show it as `full`.
pub(crate) fn text_style(mc: ModuleColors, hue: Hue, base: Style) -> Style {
    if matches!(mc, ModuleColors::Full | ModuleColors::Pills) { Style::hue(hue) } else { base }
}

pub(crate) fn module_segment(module: ModuleId, pieces: Vec<Piece>) -> Segment {
    Segment { module, pieces, elastic: false, target: Some(Target::Module(module)), withhold_hue: false }
}

/// A source that is down: its icon then "–", dimmed.
pub(crate) fn down(module: ModuleId, icon: char) -> Segment {
    module_segment(module, vec![piece(format!("{icon} –"), Style::MUTED)])
}

/// Zero-width characters a hostile or placeholder name could pad itself
/// with: not `char::is_whitespace` nor `char::is_control`, so `trim_name`
/// would otherwise leave them in place at the edges.
fn is_zero_width(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200d}' | '\u{feff}' | '\u{2060}')
}

/// Leading/trailing whitespace, controls and zero-width characters trimmed
/// before truncating: a name made only of these shows nothing, not a blank
/// name piece or a stray space.
pub(crate) fn trim_name(name: &str) -> &str {
    name.trim_matches(|c: char| c.is_whitespace() || c.is_control() || is_zero_width(c))
}

/// The launcher's button: always shown, one click zone.
pub(crate) fn launcher() -> Segment {
    module_segment(ModuleId::Launcher, vec![piece(LAUNCHER.to_string(), Style::NORMAL)])
}

/// The power button: ⏻ alone, one click zone; none when its menu would have no row (`[quick]`'s
/// lock, logout, reboot and poweroff all empty or hidden by `[power] builtins = false`, and no
/// `[[power.entry]]`).
pub(crate) fn power(c: &BarConfig) -> Option<Segment> {
    any_power_rows(c).then(|| module_segment(ModuleId::Power, vec![piece(POWER.to_string(), Style::NORMAL)]))
}

/// The quick panel's button: `[quick] glyph` alone, one click zone; none when the glyph is empty.
pub(crate) fn quick(c: &alpheus_config::config::QuickConfig) -> Option<Segment> {
    (!c.glyph.is_empty()).then(|| module_segment(ModuleId::Quick, vec![piece(c.glyph.clone(), Style::NORMAL)]))
}

/// The privacy indicators: a glyph per held device, joined by one space, each in
/// its own hue (orange, green, red) whatever `module_colors` says; the microphone dim while the
/// default source is muted. None when nothing is shown. One click zone, no block hue.
pub(crate) fn privacy(p: &CaptureView) -> Option<Segment> {
    let shown = p.shown();
    let mic = if p.mic_muted() { Style::MUTED } else { Style::hue(Hue::Orange) };
    let mut pieces: Vec<Piece> = Vec::new();
    for (on, glyph, style) in [
        (shown.mic.active(), MIC, mic),
        (shown.camera.active(), CAMERA, Style::hue(Hue::Green)),
        (shown.screen.active(), SCREEN, Style::hue(Hue::Red)),
    ] {
        if on {
            let sep = if pieces.is_empty() { "" } else { " " };
            pieces.push(piece(format!("{sep}{glyph}"), style));
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let mut segment = module_segment(ModuleId::Privacy, pieces);
    segment.withhold_hue = true;
    Some(segment)
}

/// Whether the menu has any row: the ⏻ button, `--power` and the Tools built-in exist only then.
/// `!rows(c).is_empty()` without building the list (the bar asks at every layout).
pub(crate) fn any_power_rows(c: &BarConfig) -> bool {
    (c.power.builtins && c.quick.any_session_command()) || !c.power.entry.is_empty()
}

/// The failed units: `󰀦 N` in the error role, whatever `module_colors` says,
/// one click zone, no block hue. None at 0 and while neither manager's count is known.
pub(crate) fn failed(f: &Failed) -> Option<Segment> {
    let n = crate::state::failed_total(f).filter(|n| *n > 0)?;
    Some(module_segment(ModuleId::Failed, vec![piece(format!("{FAILED} {n}"), Style::ERROR)]))
}

/// The Shield glyph: only while the mode is on, always green (the one fixed hue
/// of its block, whatever `module_colors` says), a mode that must not be forgotten. One click zone.
pub(crate) fn shield(state: Option<bool>) -> Option<Segment> {
    (state == Some(true)).then(|| {
        let mut segment = module_segment(ModuleId::Shield, vec![piece(SHIELD.to_string(), Style::hue(Hue::Green))]);
        segment.withhold_hue = true;
        segment
    })
}

/// The timer's chip: the glyph then the text, in the yellow (the glyph under
/// `icons`, both under `full`) while it runs; dim while paused or at rest; `done` in warn. One click
/// zone. None without a chip.
pub(crate) fn timer(chip: Option<&TimerChip>, mc: ModuleColors) -> Option<Segment> {
    let c = chip?;
    let (icon, text) = match c.look {
        ChipLook::Running => (icon_style(mc, Hue::Yellow, Style::NORMAL), text_style(mc, Hue::Yellow, Style::NORMAL)),
        ChipLook::Paused | ChipLook::Idle => (Style::MUTED, Style::MUTED),
        ChipLook::Done | ChipLook::Warn => (Style::WARN, Style::WARN),
    };
    let pieces = match &c.text {
        Some(t) => vec![piece(format!("{} ", c.glyph), icon), piece(t.clone(), text)],
        None => vec![piece(c.glyph.to_string(), icon)],
    };
    let mut segment = module_segment(ModuleId::Timer, pieces);
    // Dim states take no hue behind them under `pills` (as a paused media block).
    segment.withhold_hue = matches!(c.look, ChipLook::Idle | ChipLook::Paused);
    Some(segment)
}

pub(crate) fn volume(feed: &Feed<SoundState>, mc: ModuleColors) -> Option<Segment> {
    let v = match feed {
        Feed::Waiting | Feed::Ready(SoundState { sink: None, .. }) => return None,
        Feed::Down => return Some(down(ModuleId::Volume, VOLUME_HIGH)),
        Feed::Ready(SoundState { sink: Some(v), .. }) => *v,
    };
    let pieces = if v.muted {
        vec![piece(format!("{VOLUME_OFF} "), Style::MUTED), piece("muted".to_string(), Style::MUTED)]
    } else {
        let icon = if v.percent < 34 {
            VOLUME_LOW
        } else if v.percent < 67 {
            VOLUME_MEDIUM
        } else {
            VOLUME_HIGH
        };
        vec![
            piece(format!("{icon} "), icon_style(mc, Hue::Blue, Style::NORMAL)),
            piece(format!("{}%", v.percent), text_style(mc, Hue::Blue, Style::NORMAL)),
        ]
    };
    Some(module_segment(ModuleId::Volume, pieces))
}

pub(crate) fn network(feed: &Feed<NetState>, mc: ModuleColors) -> Option<Segment> {
    let pieces = match feed {
        Feed::Waiting | Feed::Ready(NetState::Absent) => return None,
        Feed::Down => return Some(down(ModuleId::Network, NETWORK_DOWN)),
        Feed::Ready(NetState::Offline) => vec![piece(OFFLINE.to_string(), Style::MUTED)],
        // Icons only, never a network's name: the primary link's, then the VPN count.
        Feed::Ready(NetState::Online { link, vpns, reach, .. }) => {
            let icon = match link {
                Link::Wifi => WIFI,
                Link::Ethernet => ETHERNET,
                Link::Vpn => VPN,
                Link::Other => NETWORK_OTHER,
            };
            let mut v = if *reach != Reach::Full {
                vec![piece(format!("{icon} !"), Style::ERROR)]
            } else {
                vec![piece(icon.to_string(), icon_style(mc, Hue::Cyan, Style::NORMAL))]
            };
            match *vpns {
                0 => {}
                1 => v.push(piece(format!(" {VPN}"), Style::ACCENT)),
                n => v.push(piece(format!(" {VPN} {n}"), Style::ACCENT)),
            }
            v
        }
    };
    Some(module_segment(ModuleId::Network, pieces))
}

pub(crate) fn bluetooth(feed: &Feed<BtState>, mc: ModuleColors) -> Option<Segment> {
    let pieces = match feed {
        Feed::Waiting | Feed::Ready(BtState::Absent | BtState::Off) => return None,
        Feed::Down => return Some(down(ModuleId::Bluetooth, BLUETOOTH)),
        Feed::Ready(BtState::On { devices }) => match devices.first() {
            None => vec![piece(BLUETOOTH.to_string(), Style::MUTED)],
            Some(d) => {
                let name = trim_name(&d.name);
                let icon = icon_style(mc, Hue::Purple, Style::ACCENT);
                let mut v = if name.is_empty() {
                    vec![piece(BLUETOOTH_CONNECTED.to_string(), icon)]
                } else {
                    vec![
                        piece(format!("{BLUETOOTH_CONNECTED} "), icon),
                        piece(truncate(name, DEVICE_MAX), text_style(mc, Hue::Purple, Style::NORMAL)),
                    ]
                };
                if let Some(b) = d.battery {
                    v.push(piece(format!(" {b}%"), battery::charge_style(b, Style::MUTED)));
                }
                if devices.len() > 1 {
                    v.push(piece(format!(" +{}", devices.len() - 1), Style::MUTED));
                }
                v
            }
        },
    };
    Some(module_segment(ModuleId::Bluetooth, pieces))
}

pub const MEMORY: char = '\u{f035b}'; // md-memory
pub const CPU: char = '\u{f061a}'; // md-chip
pub const THERMOMETER: char = '\u{f050f}'; // md-thermometer
pub const DOWNLOAD: char = '\u{f01da}'; // md-download
pub const UPLOAD: char = '\u{f0552}'; // md-upload
pub const HARDDISK: char = '\u{f02ca}'; // md-harddisk
pub const GPU: char = '\u{f08ae}'; // md-expansion-card
/// From this temperature (°C), the error tint (waybar's critical threshold).
pub const HOT: i16 = 85;

/// A byte rate, at most five cells: `0B`..`999B`, then `K`, `M`, `G` (1024 steps, one decimal under
/// 10, none above), the number capped at 9999 (`9999G`).
pub(crate) fn rate(bytes_per_s: u64) -> String {
    if bytes_per_s < 1000 {
        return format!("{bytes_per_s}B");
    }
    let mut v = bytes_per_s as f64 / 1024.0;
    for unit in ['K', 'M', 'G'] {
        if unit == 'G' {
            v = v.min(9999.0);
        }
        if unit == 'G' || v.round() < 1000.0 {
            return if (v * 10.0).round() < 100.0 { format!("{v:.1}{unit}") } else { format!("{v:.0}{unit}") };
        }
        v /= 1024.0;
    }
    unreachable!()
}

fn figure(pieces: &mut Vec<Piece>, gap: &str, icon: char, hue: Hue, text: String, mc: ModuleColors) {
    pieces.push(piece(format!("{gap}{icon}"), icon_style(mc, hue, Style::NORMAL)));
    pieces.push(piece(format!(" {text}"), text_style(mc, hue, Style::NORMAL)));
}

/// A temperature: its hue, the error tint as a whole from `HOT`.
fn temperature_figure(pieces: &mut Vec<Piece>, gap: &str, icon: char, t: i16, hue: Hue, mc: ModuleColors) {
    if t >= HOT {
        pieces.push(piece(format!("{gap}{icon} {t}°"), Style::ERROR));
    } else {
        figure(pieces, gap, icon, hue, format!("{t}°"), mc);
    }
}

/// The resources: an icon and a figure each, in the order `show` lists them, nothing padded. An item
/// whose source has no figure is skipped (the CPU alone shows `…%` before its first reading); None
/// when no item is left.
pub(crate) fn resources(r: &Resources, show: &[ResourceItem], mc: ModuleColors) -> Option<Segment> {
    let s = r.last()?;
    let mut pieces: Vec<Piece> = Vec::new();
    for &item in show {
        // The first piece has no leading gap; the others are three cells apart.
        let gap = if pieces.is_empty() { "" } else { "   " };
        match item {
            ResourceItem::Cpu => {
                let text = s.cpu.map_or_else(|| "…%".to_string(), |p| format!("{p}%"));
                // The CPU's icon owns its trailing space (the bar has always drawn it so).
                pieces.push(piece(format!("{gap}{CPU} "), icon_style(mc, Hue::Orange, Style::NORMAL)));
                pieces.push(piece(text, text_style(mc, Hue::Orange, Style::NORMAL)));
            }
            // Tenths of GiB, one decimal (the decimal part is always ".D").
            ResourceItem::Memory => {
                if let Some(m) = s.memory {
                    figure(&mut pieces, gap, MEMORY, Hue::Yellow, format!("{}.{}G", m / 10, m % 10), mc);
                }
            }
            ResourceItem::Temperature => {
                if let Some(t) = s.temperature {
                    temperature_figure(&mut pieces, gap, THERMOMETER, t, Hue::Red, mc);
                }
            }
            ResourceItem::Net => {
                if let Some(n) = s.net {
                    figure(&mut pieces, gap, DOWNLOAD, Hue::Cyan, format!("{} ", rate(n.down)), mc);
                    figure(&mut pieces, "", UPLOAD, Hue::Cyan, rate(n.up), mc);
                }
            }
            // The fullest of the listed paths: see docs/decisions.md, "The bar shows the fullest
            // disk, the popup one block per path".
            ResourceItem::Disk => {
                if let Some(d) = s.disks.iter().flatten().max() {
                    figure(&mut pieces, gap, HARDDISK, Hue::Blue, format!("{d}%"), mc);
                }
            }
            // Usage when read, the degrees when read, both one after the other (`gpu_metric`).
            ResourceItem::Gpu => match (s.gpu_busy, s.gpu) {
                (Some(b), t) => {
                    figure(&mut pieces, gap, GPU, Hue::Purple, format!("{}%", b.percent), mc);
                    if let Some(t) = t {
                        let style = if t >= HOT { Style::ERROR } else { text_style(mc, Hue::Purple, Style::NORMAL) };
                        pieces.push(piece(format!(" {t}°"), style));
                    }
                }
                (None, Some(t)) => temperature_figure(&mut pieces, gap, GPU, t, Hue::Purple, mc),
                (None, None) => {}
            },
        }
    }
    if pieces.is_empty() {
        return None;
    }
    Some(module_segment(ModuleId::Resources, pieces))
}

/// The media module: `▶ Title` while playing, in the purple as `module_colors`
/// says; `⏸ Title` while paused, dimmed whatever it says (a state wins over the hue); None without
/// a player playing or paused. The whole segment is one click zone.
pub(crate) fn media(view: Option<&MediaView>, mc: ModuleColors) -> Option<Segment> {
    let v = view?;
    let (mark, icon, text) = if v.playing {
        (PLAY, icon_style(mc, Hue::Purple, Style::NORMAL), text_style(mc, Hue::Purple, Style::NORMAL))
    } else {
        (PAUSE, Style::MUTED, Style::MUTED)
    };
    let pieces = if v.title.is_empty() {
        vec![piece(mark.to_string(), icon)]
    } else {
        vec![piece(format!("{mark} "), icon), piece(v.title.clone(), text)]
    };
    let mut segment = module_segment(ModuleId::Media, pieces);
    segment.withhold_hue = !v.playing;
    Some(segment)
}

/// The bell: `󰂚`, then ` N` in the accent with N unread; the
/// crossed `󰂛` under do-not-disturb; all dimmed under do-not-disturb or while another server holds
/// the name. Never a hue, whatever `module_colors` says. None before the server has said anything.
/// The whole segment is one click zone.
pub(crate) fn notifications(view: Option<&NotifyView>) -> Option<Segment> {
    let v = view?;
    let glyph = if v.dnd { BELL_OFF } else { BELL };
    let count = match v.unread {
        0 => String::new(),
        n if n > UNREAD_MAX => format!(" {UNREAD_MAX}+"),
        n => format!(" {n}"),
    };
    let pieces = if v.dnd || !v.serving {
        vec![piece(format!("{glyph}{count}"), Style::MUTED)]
    } else if count.is_empty() {
        vec![piece(glyph.to_string(), Style::NORMAL)]
    } else {
        vec![piece(glyph.to_string(), Style::NORMAL), piece(count, Style::ACCENT)]
    };
    Some(module_segment(ModuleId::Notifications, pieces))
}

/// One tray icon: a glyph NORMAL, a letter BOLD_ACCENT (the
/// clock's style: "bold accent colour, no background"); NeedsAttention ERROR
/// whatever it is; Passive MUTED (`dim`), as Active (`show`) or not drawn
/// (`hide`). Its own zone: the gestures go to that item.
fn tray_piece(i: &TrayIcon, passive: Passive) -> Option<Piece> {
    let (text, style) = match &i.icon {
        Icon::Glyph(g) => (g.clone(), Style::NORMAL),
        Icon::Letter(c) => (c.to_string(), Style::BOLD_ACCENT),
    };
    let style = match (i.status, passive) {
        (Status::NeedsAttention, _) => Style::ERROR,
        (Status::Passive, Passive::Hide) => return None,
        (Status::Passive, Passive::Dim) => Style::MUTED,
        _ => style,
    };
    Some(Piece { text, style, target: Some(Target::TrayItem(i.key.clone())) })
}

/// None when nothing is drawn (no icon, or all passive and hidden). One
/// piece per icon, separated by one blank cell, each its own
/// zone (Target::TrayItem); no zone over the whole segment.
pub(crate) fn tray(icons: &[TrayIcon], config: &TrayConfig) -> Option<Segment> {
    let mut pieces = Vec::new();
    for p in icons.iter().filter_map(|i| tray_piece(i, config.passive)) {
        if !pieces.is_empty() {
            pieces.push(piece(" ", Style::NORMAL));
        }
        pieces.push(p);
    }
    if pieces.is_empty() {
        return None;
    }
    Some(Segment { module: ModuleId::Tray, pieces, elastic: false, target: None, withhold_hue: false })
}

mod capture_view;
pub use capture_view::CaptureView;
pub(crate) mod battery;
#[cfg(test)]
mod tests;

/// A layout's short name: the two or three ASCII letters in its parentheses (`English (US)` →
/// `us`), else its first two characters (`French (AZERTY)` → `fr`), lower case.
pub fn short_layout(name: &str) -> String {
    let inner = name.rsplit_once('(').and_then(|(_, rest)| rest.split_once(')')).map(|(inner, _)| inner);
    match inner {
        Some(code) if (2..=3).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphabetic()) => code.to_ascii_lowercase(),
        _ => name.chars().take(2).flat_map(char::to_lowercase).collect(),
    }
}

/// The keyboard module: `󰌌 us`, then the bind mode in the accent when it is not `default` and
/// `show_mode` is on. None while neither is known (a compositor that gives neither, or before its
/// first snapshot), and when the source is down: a layout is not a status that can be "down".
/// No click zone (display only).
pub(crate) fn keyboard(feed: &Feed<CompositorState>, cfg: &KeyboardConfig) -> Option<Segment> {
    let Feed::Ready(state) = feed else { return None };
    let mode = state.mode.as_deref().filter(|m| cfg.show_mode && *m != "default");
    let layout = state.layout.as_deref().map(|l| if cfg.short { short_layout(l) } else { l.to_string() });
    if layout.is_none() && mode.is_none() {
        return None;
    }
    let mut pieces = vec![piece(layout.map_or_else(|| KEYBOARD.to_string(), |l| format!("{KEYBOARD} {l}")), Style::NORMAL)];
    if let Some(m) = mode {
        pieces.push(piece(format!(" {m}"), Style::ACCENT));
    }
    Some(Segment { target: None, ..module_segment(ModuleId::Keyboard, pieces) })
}
