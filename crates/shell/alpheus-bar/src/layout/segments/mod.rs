//! The cells of each system module and of the small blocks beside them. The modules: volume,
//! network, Bluetooth, the resources, the tray; the blocks: the bell, the privacy indicators, the
//! Shield glyph, the failed-units count, the timer chip, the keyboard layout, the power button.
//!
//! One function per module, each answering None when it has nothing to show — waiting for its first
//! reading, or nothing to report. A source that is down shows its icon and then `–`, so a module
//! never disappears because a service went away. The whole segment is one click zone, except the
//! tray's, which has one per icon. The hue a module wears comes from `modules::table::MODULES`, and how
//! much of it is worn from `module_colors`; a state (a low battery, a hot sensor, a muted sink)
//! wins over the hue.
//!
//! Never:
//! - draw a figure the state does not hold: every number comes from `state::bar::Bar`, never from a
//!   reading made here;
//! - lose a state to a hue: the `withhold_hue` segments (the Shield's green, the failed count's
//!   error colour) and the state colours are pinned by the themes tests
//!   (`every_preset_is_legible_in_both_modes` keeps every one of them legible);
//! - name a colour: a piece carries a role or a hue of the theme.
//!
//! See: docs/features/bar.md (what each module draws), docs/features/themes.md (the hues and what
//! `module_colors` does), docs/decisions.md ("A source that is down is not a state").

pub mod custom;
pub mod glyphs;
pub mod resources;
pub mod tray;
pub mod workspaces;

use crate::layout::battery;
use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::grid::truncate::truncate;
use crate::layout::icons::{self, POWER};
use crate::layout::piece::{Piece, piece};
use crate::layout::segment::Segment;
use crate::layout::segments::glyphs::{
    BELL, BELL_OFF, BLUETOOTH, BLUETOOTH_CONNECTED, ETHERNET, FAILED, KEYBOARD, LAUNCHER, NETWORK_DOWN, NETWORK_OTHER, OFFLINE, PAUSE,
    PLAY, SHIELD, VOLUME_HIGH, VOLUME_LOW, VOLUME_MEDIUM, VOLUME_OFF, VPN, WIFI,
};
use crate::layout::target::Target;
use crate::state::bar::Bar;
use crate::state::capture_view::CaptureView;
use crate::state::failed::Failed;
use crate::state::feed::Feed;
use alpheus_base::sys::clock;
use alpheus_common::text::short_layout;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_config::{bar::bar_config::BarConfig, bar::module_id::ModuleId, modules::keyboard_config::KeyboardConfig};
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::privacy::capture::{CAMERA, MIC, SCREEN};
use alpheus_vocab::timer::chip_look::ChipLook;
use alpheus_vocab::timer::timer_chip::TimerChip;

/// The most unread notifications the bell counts; beyond, "99+".
pub const UNREAD_MAX: u16 = 99;

/// Longest Bluetooth device name, in cells (then "…").
pub const DEVICE_MAX: u16 = 16;

/// A module's icon: its fixed hue when `module_colors` is `icons` or `full`,
/// `base` otherwise. Only for a module in its normal state: warn, error and the dimmed states
/// never go through here.
pub fn icon_style(mc: ModuleColors, hue: Hue, base: Style) -> Style {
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

/// `down` for a module of the block that never moves: as wide as its icon and percentage.
pub(crate) fn down_figure(module: ModuleId, icon: char) -> Segment {
    module_segment(module, vec![piece(format!("{icon} –   "), Style::MUTED)])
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
pub fn power(c: &BarConfig) -> Option<Segment> {
    any_power_rows(c).then(|| module_segment(ModuleId::Power, vec![piece(POWER.to_string(), Style::NORMAL)]))
}

/// The quick panel's button: `[quick] glyph` alone, one click zone; none when the glyph is empty.
pub(crate) fn quick(c: &alpheus_config::panels::quick_config::QuickConfig) -> Option<Segment> {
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
pub fn any_power_rows(c: &BarConfig) -> bool {
    (c.power.builtins && c.quick.any_session_command()) || !c.power.entry.is_empty()
}

/// The failed units: `󰀦 N` in the error role, whatever `module_colors` says,
/// one click zone, no block hue. None at 0 and while neither manager's count is known.
pub(crate) fn failed(f: &Failed) -> Option<Segment> {
    let n = crate::state::failed::failed_total(f).filter(|n| *n > 0)?;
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

pub(crate) fn volume(
    feed: &Feed<SoundState>,
    cfg: &alpheus_config::modules::volume_config::VolumeConfig,
    mc: ModuleColors,
) -> Option<Segment> {
    let v = match feed {
        Feed::Waiting | Feed::Ready(SoundState { sink: None, .. }) => return None,
        Feed::Down if cfg.compact => return Some(down(ModuleId::Volume, VOLUME_HIGH)),
        Feed::Down => return Some(down_figure(ModuleId::Volume, VOLUME_HIGH)),
        Feed::Ready(SoundState { sink: Some(v), .. }) => *v,
    };
    let pieces = if v.muted {
        if cfg.compact {
            vec![piece(VOLUME_OFF.to_string(), Style::MUTED)]
        } else {
            // A dash in the percentage's four cells: muting moves nothing.
            vec![piece(format!("{VOLUME_OFF} "), Style::MUTED), piece("—   ".to_string(), Style::MUTED)]
        }
    } else {
        let icon = if v.percent < 34 {
            VOLUME_LOW
        } else if v.percent < 67 {
            VOLUME_MEDIUM
        } else {
            VOLUME_HIGH
        };
        if cfg.compact {
            vec![piece(icon.to_string(), icon_style(mc, Hue::Blue, Style::NORMAL))]
        } else {
            vec![
                piece(format!("{icon} "), icon_style(mc, Hue::Blue, Style::NORMAL)),
                piece(format!("{:<4}", format!("{}%", v.percent)), text_style(mc, Hue::Blue, Style::NORMAL)),
            ]
        }
    };
    Some(module_segment(ModuleId::Volume, pieces))
}

/// The network's segment; `badge` when no `vpn` module is listed, and the VPNs are drawn here.
pub(crate) fn network(feed: &Feed<NetState>, badge: bool, mc: ModuleColors) -> Option<Segment> {
    let pieces = match feed {
        Feed::Waiting | Feed::Ready(NetState::Absent) => return None,
        Feed::Down => return Some(down(ModuleId::Network, NETWORK_DOWN)),
        Feed::Ready(NetState::Offline) => vec![piece(format!("{OFFLINE}  "), Style::MUTED)],
        // The primary link's icon, never a network's name, then the badge when it is drawn here.
        // Without one the cells of the portal's ` !` are kept blank, so the mark moves nothing.
        Feed::Ready(NetState::Online { link, vpns, reach, .. }) => {
            let icon = match link {
                Link::Wifi => WIFI,
                Link::Ethernet => ETHERNET,
                Link::Vpn => VPN,
                Link::Other => NETWORK_OTHER,
            };
            let badge = vpn_badge(*vpns).filter(|_| badge);
            let (text, style) = match (*reach != Reach::Full, &badge) {
                (true, _) => (format!("{icon} !"), Style::ERROR),
                (false, Some(_)) => (icon.to_string(), icon_style(mc, Hue::Cyan, Style::NORMAL)),
                (false, None) => (format!("{icon}  "), icon_style(mc, Hue::Cyan, Style::NORMAL)),
            };
            let mut pieces = vec![piece(text, style)];
            pieces.extend(badge.map(|b| piece(format!(" {b}"), Style::ACCENT)));
            pieces
        }
    };
    Some(module_segment(ModuleId::Network, pieces))
}

/// `󰖂`, or `󰖂 N` with several VPNs up; none without one.
fn vpn_badge(vpns: usize) -> Option<String> {
    match vpns {
        0 => None,
        1 => Some(VPN.to_string()),
        n => Some(format!("{VPN} {n}")),
    }
}

/// The VPN indicator: `󰖂`, or `󰖂 N` with several up, in the accent whatever `module_colors` says.
/// None without a VPN: it belongs to the zone that comes and goes.
pub(crate) fn vpn(feed: &Feed<NetState>) -> Option<Segment> {
    let Feed::Ready(NetState::Online { vpns, .. }) = feed else { return None };
    Some(module_segment(ModuleId::Vpn, vec![piece(vpn_badge(*vpns)?, Style::ACCENT)]))
}

pub(crate) fn bluetooth(
    feed: &Feed<BtState>,
    cfg: &alpheus_config::modules::bluetooth_config::BluetoothConfig,
    mc: ModuleColors,
) -> Option<Segment> {
    let pieces = match feed {
        Feed::Waiting | Feed::Ready(BtState::Absent | BtState::Off) => return None,
        Feed::Down => return Some(down(ModuleId::Bluetooth, BLUETOOTH)),
        Feed::Ready(BtState::On { devices }) => match devices.first() {
            None => vec![piece(BLUETOOTH.to_string(), Style::MUTED)],
            Some(d) => {
                let icon = icon_style(mc, Hue::Purple, Style::ACCENT);
                if cfg.compact {
                    let mut v = vec![piece(BLUETOOTH_CONNECTED.to_string(), icon)];
                    if let Some(b) = d.battery
                        && b < 25
                    {
                        v.push(piece(format!(" {b}%"), battery::charge_style(b, Style::WARN)));
                    }
                    v
                } else {
                    let name = trim_name(&d.name);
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
            }
        },
    };
    Some(module_segment(ModuleId::Bluetooth, pieces))
}

/// `None` with no active window: no empty segment (no separator pair around nothing),
/// rather than an empty text piece.
pub(crate) fn window(state: &Feed<CompositorState>, mc: ModuleColors) -> Option<Segment> {
    let pieces = match state {
        Feed::Waiting => vec![piece("…", Style::NORMAL)],
        Feed::Down => vec![piece("–", Style::NORMAL)],
        Feed::Ready(CompositorState { window: Some(w), .. }) => vec![
            piece(icons::glyph(&w.class).to_string(), icon_style(mc, Hue::Purple, Style::NORMAL)),
            piece(format!(" {}", w.title), text_style(mc, Hue::Purple, Style::NORMAL)),
        ],
        Feed::Ready(_) => return None,
    };
    Some(Segment { module: ModuleId::Window, pieces, elastic: true, target: None, withhold_hue: false })
}

/// The clock is a click zone only when a left click opens the calendar (`[clock] calendar`).
pub fn bar_clock(bar: &Bar) -> Segment {
    let pieces = match &bar.clock {
        None => vec![piece("…", Style::MUTED)],
        Some(h) => {
            let c = &bar.config.clock;
            let mut v = Vec::new();
            if !c.date.is_empty() {
                v.push(piece(format!("{} ", clock::format(&c.date, h)), Style::MUTED));
            }
            v.push(piece(clock::format(&c.format, h), Style::BOLD_ACCENT));
            v
        }
    };
    let target = bar.config.clock.calendar.then_some(Target::Module(ModuleId::Clock));
    Segment { module: ModuleId::Clock, pieces, elastic: false, target, withhold_hue: false }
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

/// The bell: `󰂚`, then N in the accent with N unread, in three cells (as wide as `99+`) kept blank
/// after it and at 0;
/// the crossed `󰂛` under do-not-disturb; all dimmed under do-not-disturb or while another server holds
/// the name. Never a hue, whatever `module_colors` says. None before the server has said anything.
/// The whole segment is one click zone.
pub(crate) fn notifications(view: Option<&NotifyView>) -> Option<Segment> {
    let v = view?;
    let glyph = if v.dnd { BELL_OFF } else { BELL };
    let count = match v.unread {
        0 => "    ".to_string(),
        n if n > UNREAD_MAX => format!(" {UNREAD_MAX}+"),
        n => format!(" {n:<3}"),
    };
    let pieces = if v.dnd || !v.serving {
        vec![piece(format!("{glyph}{count}"), Style::MUTED)]
    } else if v.unread == 0 {
        vec![piece(format!("{glyph}{count}"), Style::NORMAL)]
    } else {
        vec![piece(glyph.to_string(), Style::NORMAL), piece(count, Style::ACCENT)]
    };
    Some(module_segment(ModuleId::Notifications, pieces))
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
