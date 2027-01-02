//! The one-line text shown when the pointer rests on a module: its glyphs spelled out.
//!
//! Pure: each function reads the `Bar` and returns the text, None when there is nothing to say (a
//! feed still waiting, a module the bar does not draw at that moment). A feed that is down reads
//! `<Module> unavailable`. Parts are joined by ` · `, percentages read `N %`, from the same figures
//! the bar draws. `state/modules/table.rs`'s `tooltip` column points here; the hover path builds the text when
//! the tooltip shows and never refreshes it.
//!
//! Never:
//! - tell more than the bar draws: no network name, no sink or source name, no peripheral's own
//!   name (its kind instead), no app id of a window (docs/decisions.md, "A tooltip spells out only what the bar draws"; guarded by
//!   `tooltips_name_no_private_field`). A Bluetooth device's name and a window's title are drawn
//!   (cut), so they show whole;
//! - log, or panic: these run on the loop's thread for every tooltip shown.
//!
//! See: docs/features/bar.md (what each module's tooltip says), docs/decisions.md.

use crate::layout::segments;
use crate::state::bar::Bar;
use crate::state::feed::Feed;
use crate::state::modules::row::ModuleRow as _;
use alpheus_base::sys::clock;
use alpheus_config::{
    bar::module_id::ModuleId, commands::binding::Binding, commands::verb::Verb, modules::resources::resource_item::ResourceItem,
};
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::sound::sound_state::SoundState;

/// The parts of a tooltip joined as one line.
pub(crate) const JOIN: &str = " · ";

/// `Some("<module> unavailable")` for a feed that is down.
#[expect(clippy::unnecessary_wraps, reason = "each module's tooltip returns it as its `Option` answer")]
pub(crate) fn unavailable(module: &str) -> Option<String> {
    Some(format!("{module} unavailable"))
}

/// The full date: `Friday 27 November 2026`.
pub(crate) fn clock(bar: &Bar) -> Option<String> {
    let t = bar.clock.as_ref()?;
    Some(clock::format("%A %e %B %Y", t).trim().to_string())
}

/// The output's level, or that it is muted (with the level it comes back to).
pub(crate) fn volume(bar: &Bar) -> Option<String> {
    match &bar.sound {
        Feed::Waiting | Feed::Ready(SoundState { sink: None, .. }) => None,
        Feed::Down => unavailable("Volume"),
        Feed::Ready(SoundState { sink: Some(v), .. }) if v.muted => Some(format!("Volume muted ({} %)", v.percent)),
        Feed::Ready(SoundState { sink: Some(v), .. }) => Some(format!("Volume {} %", v.percent)),
    }
}

fn vpn_count(vpns: usize) -> Option<String> {
    match vpns {
        0 => None,
        1 => Some("1 VPN".to_string()),
        n => Some(format!("{n} VPNs")),
    }
}

/// The count the `vpn` module draws.
pub(crate) fn vpn(bar: &Bar) -> Option<String> {
    match &bar.network {
        Feed::Ready(NetState::Online { vpns, .. }) => vpn_count(*vpns),
        _ => None,
    }
}

/// The primary link's kind, the other VPNs' count when no `vpn` module draws it, and a limited
/// connectivity: what the icons say.
pub(crate) fn network(bar: &Bar) -> Option<String> {
    match &bar.network {
        Feed::Waiting | Feed::Ready(NetState::Absent) => None,
        Feed::Down => unavailable("Network"),
        Feed::Ready(NetState::Offline) => Some("Offline".to_string()),
        Feed::Ready(NetState::Online { link, vpns, reach, .. }) => {
            let mut parts = vec![
                match link {
                    Link::Wifi => "Wi-Fi",
                    Link::Ethernet => "Ethernet",
                    Link::Vpn => "VPN",
                    Link::Other => "Connected",
                }
                .to_string(),
            ];
            if !bar.config.modules.contains(&ModuleId::Vpn) {
                parts.extend(vpn_count(*vpns));
            }
            match reach {
                Reach::Full => {}
                Reach::Limited => parts.push("limited connectivity".to_string()),
                Reach::Portal { .. } => parts.push("login needed".to_string()),
            }
            Some(parts.join(JOIN))
        }
    }
}

/// The first device's whole name (the bar cuts it), its battery, and how many more are connected.
pub(crate) fn bluetooth(bar: &Bar) -> Option<String> {
    let devices = match &bar.bluetooth {
        Feed::Waiting | Feed::Ready(BtState::Absent | BtState::Off) => return None,
        Feed::Down => return unavailable("Bluetooth"),
        Feed::Ready(BtState::On { devices }) => devices,
    };
    let Some(first) = devices.first() else {
        return Some("Bluetooth on, nothing connected".to_string());
    };
    let name = segments::trim_name(&first.name);
    let mut parts = vec![if name.is_empty() { "Bluetooth connected".to_string() } else { name.to_string() }];
    if let Some(b) = first.battery {
        parts.push(format!("{b} %"));
    }
    if devices.len() > 1 {
        parts.push(format!("{} more", devices.len() - 1));
    }
    Some(parts.join(JOIN))
}

/// Each figure of `[resources] show`, in its order, spelled out; an item with no figure is left out,
/// as the bar leaves it out (the CPU alone reads `…` before its first figure).
pub(crate) fn resources(bar: &Bar) -> Option<String> {
    let s = bar.resources.last()?;
    let mut parts = Vec::new();
    for &item in &bar.config.resources.show {
        let part = match item {
            ResourceItem::Cpu => Some(s.cpu.map_or_else(|| "CPU …".to_string(), |p| format!("CPU {p} %"))),
            ResourceItem::Memory => s.memory.map(|m| format!("Memory {}.{} GiB", m / 10, m % 10)),
            ResourceItem::Temperature => s.temperature.map(|t| format!("Temperature {t} °C")),
            ResourceItem::Net => {
                s.net.map(|n| format!("Download {}/s, upload {}/s", segments::resources::rate(n.down), segments::resources::rate(n.up)))
            }
            // The fullest listed path, as the bar draws it; never the path itself.
            ResourceItem::Disk => s.disks.iter().flatten().max().map(|d| format!("Disk {d} %")),
            // Usage then degrees when both are read, as the bar draws them (`gpu_metric`).
            ResourceItem::Gpu => match (s.gpu_busy, s.gpu) {
                (Some(b), Some(t)) => Some(format!("GPU {} %, {t} °C", b.percent)),
                (Some(b), None) => Some(format!("GPU {} %", b.percent)),
                (None, t) => t.map(|t| format!("GPU {t} °C")),
            },
        };
        parts.extend(part);
    }
    (!parts.is_empty()).then(|| parts.join(JOIN))
}

/// The focused window's whole title (the bar cuts it); never what program it is.
pub(crate) fn window(bar: &Bar) -> Option<String> {
    match &bar.compositor {
        Feed::Waiting => None,
        Feed::Down => unavailable("Window"),
        Feed::Ready(c) => c.window.as_ref().map(|w| w.title.as_str()).filter(|t| !t.is_empty()).map(str::to_string),
    }
}

/// How many units failed, and under which manager; never which.
pub(crate) fn failed(bar: &Bar) -> Option<String> {
    let total = crate::state::failed::failed_total(&bar.failed).filter(|n| *n > 0)?;
    let noun = if total == 1 { "unit" } else { "units" };
    let by: Vec<String> = [("system", bar.failed.system), ("user", bar.failed.user)]
        .into_iter()
        .filter_map(|(manager, n)| n.filter(|n| *n > 0).map(|n| format!("{manager} {n}")))
        .collect();
    Some(format!("{total} failed {noun} ({})", by.join(", ")))
}

/// The unread count, exact (the bar caps it), and do-not-disturb.
pub(crate) fn notifications(bar: &Bar) -> Option<String> {
    let v = bar.notifications?;
    if !v.serving {
        return Some("Another notification server is running".to_string());
    }
    let mut parts = vec![if v.unread == 0 { "Nothing unread".to_string() } else { format!("{} unread", v.unread) }];
    if v.dnd {
        parts.push("do not disturb".to_string());
    }
    Some(parts.join(JOIN))
}

/// Whether the active player plays, never what: the track is not spelled out.
pub(crate) fn media(bar: &Bar) -> Option<String> {
    bar.media.as_ref().map(|m| if m.playing { "Playing" } else { "Paused" }.to_string())
}

/// That something is captured, never by which app: the glyphs already say what.
pub(crate) fn privacy(bar: &Bar) -> Option<String> {
    (!bar.privacy.shown().is_empty()).then(|| "Capture in progress".to_string())
}

/// Shield mode, while its glyph is drawn.
pub(crate) fn shield(bar: &Bar) -> Option<String> {
    bar.shield.filter(|s| s.state == Some(true)).map(|_| "Shield mode on".to_string())
}

/// The focus timer and its state, never its time: the tooltip is taken once and not refreshed, so
/// a time would freeze beside the chip that counts.
pub(crate) fn timer(bar: &Bar) -> Option<String> {
    use alpheus_vocab::timer::chip_look::ChipLook;
    let chip = bar.timer.as_ref()?;
    let state = match chip.look {
        ChipLook::Idle => return Some("Focus timer".to_string()),
        ChipLook::Running => "running",
        ChipLook::Paused => "paused",
        ChipLook::Done => "done",
        ChipLook::Warn => "power off soon",
    };
    Some(format!("Focus timer {state}"))
}

/// The text a rest of the pointer on `m` shows: its own line, then what its secondary clicks do;
/// nothing when the module has nothing to say of itself (a feed still waiting).
pub fn module(bar: &Bar, m: ModuleId) -> Option<String> {
    let text = (m.spec().tooltip?)(bar)?;
    Some(match clicks(bar, m) {
        Some(c) => format!("{text}{JOIN}{c}"),
        None => text,
    })
}

/// What the right click, the middle click and the wheel do on `m`, in the dispatch's words
/// (`actions/mod.rs`), a `[bindings.<module>]` button read first; the left click, the module's own
/// action, is not named. None when none of them does anything.
pub(crate) fn clicks(bar: &Bar, m: ModuleId) -> Option<String> {
    let buttons = bar.config.bindings.get(&m);
    let pick = |bound: Option<&Binding>, default: Option<String>| match bound {
        Some(b) => bound_word(m, b),
        None => default,
    };
    let mut parts = Vec::new();
    let right = pick(buttons.and_then(|b| b.right.as_ref()), right_word(m));
    parts.extend(right.map(|w| format!("right: {w}")));
    let middle = pick(buttons.and_then(|b| b.middle.as_ref()), middle_word(m).map(str::to_string));
    parts.extend(middle.map(|w| format!("middle: {w}")));
    let (up, down) = (buttons.and_then(|b| b.wheel_up.as_ref()), buttons.and_then(|b| b.wheel_down.as_ref()));
    if up.is_none() && down.is_none() {
        parts.extend(wheel_word(m, None).map(|w| format!("wheel: {w}")));
    } else {
        parts.extend(pick(up, wheel_word(m, Some(true)).map(str::to_string)).map(|w| format!("wheel up: {w}")));
        parts.extend(pick(down, wheel_word(m, Some(false)).map(str::to_string)).map(|w| format!("wheel down: {w}")));
    }
    (!parts.is_empty()).then(|| parts.join(JOIN))
}

/// `Sound tab` for the tab `sound`.
fn tab_word(m: ModuleId) -> Option<String> {
    let tab = m.spec().tab?;
    let mut chars = tab.chars();
    let first = chars.next()?.to_uppercase();
    Some(format!("{first}{} tab", chars.as_str()))
}

/// The launcher button: its name; the clicks follow (`clicks`).
#[expect(clippy::unnecessary_wraps, reason = "a module table's tooltip: the table's `fn(&Bar) -> Option<String>`")]
pub(crate) fn launcher(_: &Bar) -> Option<String> {
    Some("Launcher".to_string())
}

/// The right click's default, as `module_action` decides it.
fn right_word(m: ModuleId) -> Option<String> {
    match m {
        ModuleId::Launcher => Some("Tools menu".to_string()),
        ModuleId::Quick => Some("control center".to_string()),
        ModuleId::Resources => Some("monitor".to_string()),
        _ => tab_word(m),
    }
}

/// The middle click's default: `module_action`, `toggles_dnd`, `timer_middle`, `media_control`.
fn middle_word(m: ModuleId) -> Option<&'static str> {
    match m {
        ModuleId::Volume => Some("mute"),
        ModuleId::Privacy => Some("mute microphone"),
        ModuleId::Media => Some("play/pause"),
        ModuleId::Timer => Some("pause"),
        ModuleId::Notifications => Some("do not disturb"),
        _ => None,
    }
}

/// The wheel's default, both directions (`None`) or one (`Some(up)`).
fn wheel_word(m: ModuleId, up: Option<bool>) -> Option<&'static str> {
    match (m, up) {
        (ModuleId::Volume, None) => Some("volume"),
        (ModuleId::Volume, Some(true)) => Some("volume up"),
        (ModuleId::Volume, Some(false)) => Some("volume down"),
        (ModuleId::Media, None) => Some("track"),
        (ModuleId::Media, Some(true)) => Some("next track"),
        (ModuleId::Media, Some(false)) => Some("previous track"),
        _ => None,
    }
}

/// What a bound button does, in a word (`actions::bound::bound`); `none` says nothing.
fn bound_word(m: ModuleId, b: &Binding) -> Option<String> {
    Some(match b {
        Binding::Command(_) => "your command".to_string(),
        Binding::Verb(Verb::None) => return None,
        Binding::Verb(Verb::Mute) => "mute".to_string(),
        Binding::Verb(Verb::OpenTab) => return tab_word(m),
        Binding::Verb(Verb::Popup) => "popup".to_string(),
        Binding::Verb(Verb::Quick) => "quick panel".to_string(),
        Binding::Verb(Verb::Launcher) => "launcher".to_string(),
        Binding::Verb(Verb::Dnd) => "do not disturb".to_string(),
    })
}
