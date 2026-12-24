//! The popup's sizes and where each block sits: the blocks in order, a mount's label, the `Monitor…` row.

use alpheus_bar::layout::grid::{char_width, text_width};
use alpheus_config::modules::resources::{DISKS, ResourcesConfig, resource_item::ResourceItem};
use std::path::Path;

/// A row's cells, its pad cell at each end included: 40 cells; the column positions
/// inside them are this file's own.
pub const WIDTH: u16 = 40;

/// Rows each graph takes, under its figure's row.
pub const GRAPH_ROWS: u16 = 2;

/// Rows one item's block takes: its figure's row and its graph.
pub(super) const BLOCK: usize = 1 + GRAPH_ROWS as usize;

/// The popup's blocks in order: one per item of `show`, except `disk`, which gives one per
/// `disk_mounts` path (its index into `Sample::disks`); every other item, and `disk` with no list,
/// has index 0. `render`, its graphs and `monitor_row` all count these, so they never drift.
pub fn blocks(c: &ResourcesConfig) -> Vec<(ResourceItem, usize)> {
    let mut out = Vec::with_capacity(c.show.len() + DISKS);
    for &item in &c.show {
        match item {
            ResourceItem::Disk if !c.disk_mounts.is_empty() => out.extend((0..c.disk_mounts.len().min(DISKS)).map(|i| (item, i))),
            _ => out.push((item, 0)),
        }
    }
    out
}

/// `path` cut to `width` cells from the left, `…` first when cut, so the end of the path (the part
/// that tells two mounts apart) stays.
pub fn mount_label(path: &Path, width: u16) -> String {
    let text = path.to_string_lossy();
    if text_width(&text) <= width {
        return text.into_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut kept = 0u16;
    let mut start = text.len();
    for (i, ch) in text.char_indices().rev() {
        let w = char_width(ch);
        if kept.saturating_add(w) > width - 1 {
            break;
        }
        kept += w;
        start = i;
    }
    format!("…{}", &text[start..])
}

/// The `Monitor…` row's row in the `Boxed`'s coordinates: past the header and the blocks, and the
/// separator. The `min` stops at the largest `u16` rather than wrapping round.
pub fn monitor_row(c: &ResourcesConfig) -> u16 {
    (2 + BLOCK * blocks(c).len()).min(usize::from(u16::MAX)) as u16
}
