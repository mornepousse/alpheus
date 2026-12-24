//! Where a pointer is on a bar, in the band's own coordinates: the geometry, no event.
//!
//! `halo` keeps `placement::HALO_INSET` px of glow room around its band inside the surface, so the
//! event's surface-local x is that much to the right of the band's cells; every other style has no
//! inset and the event is handed on as it came.
//!
//! `dividers` also follows the block under the pointer (`Bar::hover`, painted by
//! `decorations`): a repaint is asked only when that block changes, never for a motion inside it
//! and never under another style. The pointer's own events are the only trigger: no timer.

use crate::layout::grid::group::Group;
use crate::layout::placement::{band_inset, band_top};
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_common::theme::settings::style::shape::Shape;

/// `x` moved from the surface's to the band's origin under `style`.
pub fn band_x(style: BarStyle, x: f64) -> f64 {
    x - f64::from(band_inset(style))
}

/// Whether a surface-local point (logical px) is on the band of a `surface_width` wide bar
/// `bar_height` tall under `style`: under halo the glow around it is not part of the bar, as
/// floating's margin is not. The notch's surface starts at the output's top: its first rows
/// belong to the clock's tab.
pub fn on_band(style: BarStyle, x: f64, y: f64, surface_width: u32, bar_height: u32) -> bool {
    let inset = f64::from(band_inset(style));
    let band_width = f64::from(surface_width) - 2.0 * inset;
    let top = f64::from(band_top(style));
    let first = if style.parts().shape == Shape::Notch { 0.0 } else { top };
    x >= inset && x < inset + band_width && y >= first && y < top + f64::from(bar_height)
}

/// The first cell of the block of `groups` that covers cell `col`.
fn group_at(groups: &[Group], col: u16) -> Option<u16> {
    groups.iter().find(|g| g.start <= col && col < g.end).map(|g| g.start)
}

/// Moves `slot`, the hovered block, to the one under the pointer on `output` (`col`: the cell it
/// is over; None: it left the bar). True when the bar must be painted again: the block changed.
/// Only `dividers` follows the pointer: under any other style the slot is cleared and nothing is
/// asked. A pointer leaving `output` does not clear the block another output holds.
pub fn hover_group(slot: &mut Option<(String, u16)>, style: BarStyle, output: &str, groups: &[Group], col: Option<u16>) -> bool {
    if style.parts().decoration != Decoration::Dividers {
        *slot = None;
        return false;
    }
    let found = col.and_then(|c| group_at(groups, c));
    match (slot.as_ref(), found) {
        (Some((name, start)), Some(f)) if name == output && *start == f => false,
        (_, Some(f)) => {
            *slot = Some((output.to_string(), f));
            true
        }
        (Some((name, _)), None) if name == output => {
            *slot = None;
            true
        }
        _ => false,
    }
}
