//! Where a popup goes: its positioner's rectangle under the cells it hangs from.

use alpheus_vocab::popup::anchor::Anchor;
use alpheus_vocab::popup::placement::Placement;

/// `size`: the box's logical px (`box_size`: cells and frame); `advance_logical`: a cell's width in
/// logical px (the physical advance ÷ scale), the anchor rect's unit; `bar_height`: the bar's, the
/// anchor rect's height. The anchor rect stays the icon's cells even near an edge: sliding the popup
/// is the compositor's.
pub fn placement(anchor: &Anchor, size: (u32, u32), advance_logical: f32, bar_height: u32) -> Placement {
    let left = (f32::from(anchor.start) * advance_logical).floor() as i32;
    let right = (f32::from(anchor.end.max(anchor.start + 1)) * advance_logical).ceil() as i32;
    Placement {
        anchor_x: left,
        anchor_width: (right - left).max(1),
        bar_height: bar_height.max(1) as i32,
        width: (size.0 as i32).max(1),
        height: (size.1 as i32).max(1),
    }
}

/// A cell's width in logical px: the font's physical advance at `scale`, divided by it (scale 0
/// treated as 1). The positioner speaks logical px; `Fonts::advance` is physical.
pub(crate) fn logical_advance(advance_phys: f32, scale: i32) -> f32 {
    advance_phys / scale.max(1) as f32
}
