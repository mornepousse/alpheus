//! Each item's look and its current figure, as styled pieces.

use crate::resources::series::{disk_of, net_top};
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::segments::glyphs::{CPU, DOWNLOAD, GPU, HARDDISK, MEMORY, THERMOMETER, UPLOAD};
use alpheus_bar::layout::segments::resources::{HOT, rate};
use alpheus_config::modules::resources::resource_item::ResourceItem;
use alpheus_sources::resources::readings::Resources;

/// The item's icon, hue and name: the hues are the bar's own (cpu orange, memory yellow,
/// temperature red, net cyan, disk blue, gpu purple).
pub(super) fn look(item: ResourceItem) -> (char, Hue, &'static str) {
    match item {
        ResourceItem::Cpu => (CPU, Hue::Orange, "CPU"),
        ResourceItem::Memory => (MEMORY, Hue::Yellow, "Memory"),
        ResourceItem::Temperature => (THERMOMETER, Hue::Red, "Temperature"),
        ResourceItem::Net => (DOWNLOAD, Hue::Cyan, "Network"),
        ResourceItem::Disk => (HARDDISK, Hue::Blue, "Disk"),
        ResourceItem::Gpu => (GPU, Hue::Purple, "GPU"),
    }
}

/// What an item shows when it has no figure: a dim dash.
fn no_figure() -> Vec<(String, Style)> {
    vec![("—".to_string(), Style::MUTED)]
}

/// A temperature figure, in the error colour from `HOT` (85 °C) as on the bar, else in the item's
/// hue.
fn degrees_figure(t: i16, hue: Hue) -> Vec<(String, Style)> {
    let style = if t >= HOT { Style::ERROR } else { Style::hue(hue) };
    vec![(format!("{t}°"), style)]
}

/// The item's current figure as styled pieces; `—` in the dim style when there is none.
pub(super) fn figure(item: ResourceItem, index: usize, r: &Resources) -> Vec<(String, Style)> {
    // `let ... else` leaves the function when there is no sample yet.
    let Some(s) = r.last() else { return no_figure() };
    let (_, hue, _) = look(item);
    match item {
        ResourceItem::Cpu => match s.cpu {
            Some(p) => vec![(format!("{p}%"), Style::hue(hue))],
            None => no_figure(),
        },
        ResourceItem::Disk => match disk_of(&s, index) {
            Some(p) => vec![(format!("{p}%"), Style::hue(hue))],
            None => no_figure(),
        },
        ResourceItem::Memory => match s.memory {
            // Tenths of GiB: `61` reads `6.1G`, and the total follows, dim, once it is known.
            Some(m) => {
                let mut pieces = vec![(format!("{}.{}G", m / 10, m % 10), Style::hue(hue))];
                if let Some(t) = s.memory_total {
                    pieces.push((format!(" of {}.{}G", t / 10, t % 10), Style::MUTED));
                }
                pieces
            }
            None => no_figure(),
        },
        ResourceItem::Temperature => match s.temperature {
            Some(t) => degrees_figure(t, hue),
            None => no_figure(),
        },
        // A dim `vram` share first, then the usage (after a dim `active` when it is Intel's
        // idle-residency estimate), then the degrees: each when read.
        ResourceItem::Gpu => {
            if s.gpu_busy.is_none() && s.gpu.is_none() {
                return no_figure();
            }
            let mut pieces = Vec::new();
            if let Some(v) = s.vram {
                pieces.push((format!("vram {v}% "), Style::MUTED));
            }
            if let Some(b) = s.gpu_busy {
                if b.idle_based {
                    pieces.push(("active ".to_string(), Style::MUTED));
                }
                pieces.push((format!("{}%", b.percent), Style::hue(hue)));
            }
            if let Some(t) = s.gpu {
                if s.gpu_busy.is_some() {
                    pieces.push((" ".to_string(), Style::hue(hue)));
                }
                pieces.extend(degrees_figure(t, hue));
            }
            pieces
        }
        ResourceItem::Net => match s.net {
            // The dim `peak` is the graph's top, so the reader knows what its height means.
            Some(n) => {
                let mut pieces = Vec::new();
                if let Some(top) = net_top(&r.history) {
                    pieces.push((format!("peak {} ", rate(top)), Style::MUTED));
                }
                pieces.push((format!("{DOWNLOAD} {} {UPLOAD} {}", rate(n.down), rate(n.up)), Style::hue(hue)));
                pieces
            }
            None => no_figure(),
        },
    }
}
