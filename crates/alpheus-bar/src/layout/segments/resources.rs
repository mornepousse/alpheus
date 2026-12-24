//! The resources' segment: an icon and a figure per item, and a byte rate.
//!
//! A byte rate takes five cells; a hot sensor takes the error tint.

use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::piece::{Piece, piece};
use crate::layout::segment::Segment;
use crate::layout::segments::glyphs::{CPU, DOWNLOAD, GPU, HARDDISK, MEMORY, THERMOMETER, UPLOAD};
use crate::layout::segments::{icon_style, module_segment, text_style};
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::{bar::module_id::ModuleId, modules::resources::resource_item::ResourceItem};
use alpheus_sources::resources::readings::Resources;

/// From this temperature (°C), the error tint (waybar's critical threshold).
pub const HOT: i16 = 85;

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
