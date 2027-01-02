//! The resources' segment: an icon and a figure per item, and a byte rate.
//!
//! Every figure keeps the width of its widest form, the blanks after it, so a digit more moves no
//! icon and a short figure stays next to its own; a hot sensor takes the error tint.

use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::piece::{Piece, gauge_piece, piece};
use crate::layout::segment::Segment;
use crate::layout::segments::glyphs::{CPU, DOWNLOAD, GPU, HARDDISK, MEMORY, THERMOMETER, UPLOAD};
use crate::layout::segments::{icon_style, module_segment, text_style};
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::modules::resources::{ResourcesConfig, display::ResourceDisplay, resource_item::ResourceItem};
use alpheus_sources::resources::{readings::Resources, sample::Sample};

/// From this temperature (°C), the error tint (waybar's critical threshold).
pub const HOT: i16 = 85;
/// Width of one inline micro-bar in `display = "bars" | "auto"`, in cells.
const GAUGE_CELLS: u16 = 2;
/// CPU / memory / GPU warn and critical percentages for micro-bar alerts.
const WARN_PCT: u8 = 85;
const CRIT_PCT: u8 = 95;
/// Disk warn percentage for micro-bar alerts.
const DISK_WARN_PCT: u8 = 90;

/// A byte rate, at most five cells: `0B`..`999B`, then `K`, `M`, `G` (1024 steps, one decimal under
/// 10, none above), the number capped at 9999 (`9999G`).
pub fn rate(bytes_per_s: u64) -> String {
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

/// A percentage in the four cells of `100%`.
fn percent(p: impl std::fmt::Display) -> String {
    format!("{:<4}", format!("{p}%"))
}

/// Degrees in four cells, as a three-digit reading takes.
fn degrees(t: i16) -> String {
    format!("{:<4}", format!("{t}°"))
}

/// A temperature: its hue, the error tint as a whole from `HOT`.
fn temperature_figure(pieces: &mut Vec<Piece>, gap: &str, icon: char, t: i16, hue: Hue, mc: ModuleColors) {
    if t >= HOT {
        pieces.push(piece(format!("{gap}{icon} {}", degrees(t)), Style::ERROR));
    } else {
        figure(pieces, gap, icon, hue, degrees(t), mc);
    }
}

/// Tenths of GiB, one decimal (the decimal part is always ".D").
fn gib(tenths: u16) -> String {
    format!("{}.{}G", tenths / 10, tenths % 10)
}

/// The resources: in `text` mode an icon and a figure each; in `bars` / `auto` mode a 2-cell
/// inline micro-gauge per item, plus the alert figure in `auto` when an item crosses its threshold.
pub(crate) fn resources(r: &Resources, cfg: &ResourcesConfig, mc: ModuleColors) -> Option<Segment> {
    let s = r.last()?;
    if cfg.display != ResourceDisplay::Text {
        return gauge_resources(s, &cfg.show, cfg.display == ResourceDisplay::Auto, mc);
    }
    let show = &cfg.show;
    let mut pieces: Vec<Piece> = Vec::new();
    for &item in show {
        // The first piece has no leading gap; the others are one cell apart.
        let gap = if pieces.is_empty() { "" } else { " " };
        match item {
            ResourceItem::Cpu => {
                let text = s.cpu.map_or_else(|| percent('…'), percent);
                // The CPU's icon owns its trailing space (the bar has always drawn it so).
                pieces.push(piece(format!("{gap}{CPU} "), icon_style(mc, Hue::Orange, Style::NORMAL)));
                pieces.push(piece(text, text_style(mc, Hue::Orange, Style::NORMAL)));
            }
            ResourceItem::Memory => {
                if let Some(m) = s.memory {
                    // From 10 GiB installed the figure can take five cells: they are kept from the start.
                    let width = s.memory_total.map_or(0, |t| gib(t).len()).max(4);
                    figure(&mut pieces, gap, MEMORY, Hue::Yellow, format!("{:<width$}", gib(m)), mc);
                }
            }
            ResourceItem::Temperature => {
                if let Some(t) = s.temperature {
                    temperature_figure(&mut pieces, gap, THERMOMETER, t, Hue::Red, mc);
                }
            }
            ResourceItem::Net => {
                if let Some(n) = s.net {
                    figure(&mut pieces, gap, DOWNLOAD, Hue::Cyan, format!("{:<4} ", rate(n.down)), mc);
                    figure(&mut pieces, "", UPLOAD, Hue::Cyan, format!("{:<4}", rate(n.up)), mc);
                }
            }
            // The fullest of the listed paths: see docs/decisions.md, "The bar shows the fullest
            // disk, the popup one block per path".
            ResourceItem::Disk => {
                if let Some(d) = s.disks.iter().flatten().max() {
                    figure(&mut pieces, gap, HARDDISK, Hue::Blue, percent(d), mc);
                }
            }
            ResourceItem::Gpu => gpu_figures(&mut pieces, gap, s, mc),
        }
    }
    if pieces.is_empty() {
        return None;
    }
    Some(module_segment(ModuleId::Resources, pieces))
}

/// Usage when read, the degrees when read, both one after the other (`gpu_metric`).
fn gpu_figures(pieces: &mut Vec<Piece>, gap: &str, s: Sample, mc: ModuleColors) {
    match (s.gpu_busy, s.gpu) {
        (Some(b), t) => {
            figure(pieces, gap, GPU, Hue::Purple, percent(b.percent), mc);
            if let Some(t) = t {
                let style = if t >= HOT { Style::ERROR } else { text_style(mc, Hue::Purple, Style::NORMAL) };
                pieces.push(piece(format!(" {}", degrees(t)), style));
            }
        }
        (None, Some(t)) => temperature_figure(pieces, gap, GPU, t, Hue::Purple, mc),
        (None, None) => {}
    }
}

/// One metric reduced to a micro-bar fill (0..=100), its tint and an optional spike figure.
struct MetricGauge {
    percent: u8,
    style: Style,
    alert: Option<(String, Style)>,
}

fn level_alert(pct: u8, warn: u8, text: impl FnOnce() -> String, hue: Hue, mc: ModuleColors) -> MetricGauge {
    if pct >= CRIT_PCT {
        MetricGauge { percent: pct.min(100), style: Style::ERROR, alert: Some((text(), Style::ERROR)) }
    } else if pct >= warn {
        MetricGauge { percent: pct.min(100), style: Style::WARN, alert: Some((text(), Style::WARN)) }
    } else {
        MetricGauge { percent: pct.min(100), style: icon_style(mc, hue, Style::MUTED), alert: None }
    }
}

fn temp_percent(t: i16) -> u8 {
    (((t - 30).clamp(0, 70) as u32) * 100 / 70) as u8
}

fn temp_gauge(t: i16, hue: Hue, mc: ModuleColors) -> MetricGauge {
    let percent = temp_percent(t);
    if t >= HOT {
        MetricGauge { percent, style: Style::ERROR, alert: Some((format!("{t}°"), Style::ERROR)) }
    } else {
        MetricGauge { percent, style: icon_style(mc, hue, Style::MUTED), alert: None }
    }
}

fn net_percent(bytes_per_s: u64) -> u8 {
    if bytes_per_s == 0 {
        return 0;
    }
    // Log scale from 1 KiB/s (~15 %) to 100 MiB/s (100 %).
    let log = (bytes_per_s as f64).log10();
    (((log - 2.0) / 6.0).clamp(0.0, 1.0) * 100.0).round() as u8
}

fn item_gauge(s: Sample, item: ResourceItem, mc: ModuleColors) -> Option<MetricGauge> {
    match item {
        ResourceItem::Cpu => {
            let p = s.cpu.unwrap_or(0);
            Some(level_alert(p, WARN_PCT, || format!("{p}%"), Hue::Orange, mc))
        }
        ResourceItem::Memory => {
            let used = s.memory?;
            let pct = s.memory_total.filter(|&t| t > 0).map_or(0, |t| ((u32::from(used) * 100) / u32::from(t)).min(100) as u8);
            Some(level_alert(pct, WARN_PCT, || format!("{}.{}G", used / 10, used % 10), Hue::Yellow, mc))
        }
        ResourceItem::Temperature => s.temperature.map(|t| temp_gauge(t, Hue::Red, mc)),
        ResourceItem::Disk => {
            let d = s.disks.iter().flatten().max().copied()?;
            Some(level_alert(d, DISK_WARN_PCT, || format!("{d}%"), Hue::Blue, mc))
        }
        ResourceItem::Gpu => match (s.gpu_busy, s.gpu) {
            (_, Some(t)) if t >= HOT => Some(temp_gauge(t, Hue::Purple, mc)),
            (Some(b), _) => Some(level_alert(b.percent, WARN_PCT, || format!("{}%", b.percent), Hue::Purple, mc)),
            (None, Some(t)) => Some(temp_gauge(t, Hue::Purple, mc)),
            (None, None) => None,
        },
        ResourceItem::Net => s.net.map(|n| MetricGauge {
            percent: net_percent(n.down.saturating_add(n.up)),
            style: icon_style(mc, Hue::Cyan, Style::MUTED),
            alert: None,
        }),
    }
}

fn gauge_resources(s: Sample, show: &[ResourceItem], show_alerts: bool, mc: ModuleColors) -> Option<Segment> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut alerts: Vec<(String, Style)> = Vec::new();
    for &item in show {
        let Some(g) = item_gauge(s, item, mc) else { continue };
        if !pieces.is_empty() {
            pieces.push(piece(" ", Style::NORMAL));
        }
        pieces.push(gauge_piece(GAUGE_CELLS, g.percent, g.style));
        if show_alerts && let Some(a) = g.alert {
            alerts.push(a);
        }
    }
    if pieces.is_empty() {
        return None;
    }
    for (text, style) in alerts {
        pieces.push(piece(format!(" {text}"), style));
    }
    Some(module_segment(ModuleId::Resources, pieces))
}
