//! The graphs' series: each item's points in permille, and the network's scale.

use crate::resources::figure::look;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::widgets::boxed::Series;
use alpheus_config::modules::resources::resource_item::ResourceItem;
use alpheus_sources::resources::{
    history::{HISTORY, History},
    sample::Sample,
};

/// The network graph's lowest top, in bytes per second (128 KiB/s): an idle link does not fill the
/// graph with noise. See docs/decisions.md, "Each resources graph has a set scale; the network's
/// follows its peak, with a floor".
pub const NET_FLOOR: u64 = 128 * 1024;

/// A value as permille of `top` (parts in a thousand), rounded down, at most 1000; 0 when `top` is
/// 0. The product is worked out in `u128` so that a rate near `u64::MAX` cannot overflow.
fn permille(v: u64, top: u64) -> u16 {
    if top == 0 {
        return 0;
    }
    (u128::from(v) * 1000 / u128::from(top)).min(1000) as u16
}

/// One item's points in permille, oldest first, always `HISTORY` long: a ring not yet full leaves
/// leading gaps, so the newest point stays at the right edge (a fixed time axis). Net gives two
/// series, download then upload; the others one. A sample with no reading is a gap: the pass is
/// kept, so the time axis never shifts.
pub fn series(item: ResourceItem, index: usize, h: &History) -> Vec<Vec<Option<u16>>> {
    let top = net_top(h).unwrap_or(NET_FLOOR);
    // The GPU graph plots usage as soon as one sample of the ring has it, else the degrees.
    let gpu_usage = item == ResourceItem::Gpu && h.iter().any(|s| s.gpu_busy.is_some());
    let count = if item == ResourceItem::Net { 2 } else { 1 };
    let mut out = vec![vec![None; HISTORY - h.len()]; count];
    for s in h.iter() {
        // Two slots for every item, the second used by the network (its upload) alone. Each
        // scale is described in docs/decisions.md, "Each resources graph has a set scale; the
        // network's follows its peak, with a floor".
        let points: [Option<u16>; 2] = match item {
            ResourceItem::Cpu => [s.cpu.map(|p| permille(u64::from(p), 100)), None],
            ResourceItem::Disk => [disk_of(s, index).map(|p| permille(u64::from(p), 100)), None],
            ResourceItem::Memory => {
                // No total, or a total of 0, gives no point rather than a division by zero.
                let point = match (s.memory, s.memory_total) {
                    (Some(m), Some(t)) if t > 0 => Some(permille(u64::from(m), u64::from(t))),
                    _ => None,
                };
                [point, None]
            }
            ResourceItem::Temperature => [s.temperature.map(degrees), None],
            ResourceItem::Gpu if gpu_usage => [s.gpu_busy.map(|b| permille(u64::from(b.percent), 100)), None],
            ResourceItem::Gpu => [s.gpu.map(degrees), None],
            ResourceItem::Net => match s.net {
                Some(n) => [Some(permille(n.down, top)), Some(permille(n.up, top))],
                None => [None, None],
            },
        };
        // The first slot goes to the first series, the second to the second (a one-series item
        // has no second column, so its `None` is dropped by `zip`).
        for (column, p) in out.iter_mut().zip(points) {
            column.push(p);
        }
    }
    out
}

/// The `index`th disk's figure; None past `DISKS`.
pub(super) fn disk_of(s: &Sample, index: usize) -> Option<u8> {
    s.disks.get(index).copied().flatten()
}

/// °C on a 0 to 100 scale, in permille: a reading below 0 or above 100 is clamped.
fn degrees(t: i16) -> u16 {
    permille(t.clamp(0, 100) as u64, 100)
}

/// The network graph's top: the highest download or upload in the ring, never below `NET_FLOOR`;
/// None while no sample has a net reading.
pub fn net_top(h: &History) -> Option<u64> {
    let mut highest: Option<u64> = None;
    for s in h.iter() {
        let Some(n) = s.net else { continue };
        let rate = n.down.max(n.up);
        highest = match highest {
            Some(so_far) if so_far >= rate => Some(so_far),
            _ => Some(rate),
        };
    }
    // `?` ends the function with None when no sample had a net reading.
    let top = highest?;
    Some(top.max(NET_FLOOR))
}

/// The graph's series: a filled body in the item's hue, and for the network its upload as a dim
/// line over it.
pub(super) fn graph_series(item: ResourceItem, index: usize, h: &History) -> Vec<Series> {
    let (_, hue, _) = look(item);
    let mut lines = series(item, index, h).into_iter();
    let mut out = Vec::new();
    if let Some(points) = lines.next() {
        out.push(Series { points, ink: Tint::Hue(hue), fill: true });
    }
    if let Some(points) = lines.next() {
        out.push(Series { points, ink: Tint::FgDim, fill: false });
    }
    out
}
