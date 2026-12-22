//! A pointer event on a bar, in the band's own coordinates.
//!
//! `halo` keeps `placement::HALO_INSET` px of glow room around its band inside the surface, so the
//! event's surface-local x is that much to the right of the band's cells; every other style has no
//! inset and the event is handed on as it came.
//!
//! `dividers` also follows the block under the pointer (`Bar::hover`, painted by
//! `decorations`): a repaint is asked only when that block changes, never for a motion inside it
//! and never under another style. The pointer's own events are the only trigger: no timer.

use crate::grid::Group;
use crate::painter::column_under;
use crate::placement::{band_inset, band_top};
use crate::wayland::App;
use crate::wayland::bar_index;
use alpheus_common::theme::settings::{BarStyle, Decoration, Shape};
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::seat::pointer::PointerEvent;

/// `x` moved from the surface's to the band's origin under `style`.
pub(crate) fn band_x(style: BarStyle, x: f64) -> f64 {
    x - f64::from(band_inset(style))
}

/// Whether a surface-local point (logical px) is on the band of a `surface_width` wide bar
/// `bar_height` tall under `style`: under halo the glow around it is not part of the bar, as
/// floating's margin is not. The notch's surface starts at the output's top: its first rows
/// belong to the clock's tab.
pub(crate) fn on_band(style: BarStyle, x: f64, y: f64, surface_width: u32, bar_height: u32) -> bool {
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
pub(crate) fn hover_group(slot: &mut Option<(String, u16)>, style: BarStyle, output: &str, groups: &[Group], col: Option<u16>) -> bool {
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

impl App {
    /// The bar `surface` is, and `ev` with its x in the band's coordinates; None: not a bar, or a
    /// press, motion or scroll off the band (halo's glow, a band's shadow rows). An enter, a motion or a leave also moves the
    /// hovered block of `dividers`, and repaints the bar when it changed.
    pub(crate) fn bar_pointer(&mut self, surface: &WlSurface, ev: &PointerEvent) -> Option<(usize, PointerEvent)> {
        use smithay_client_toolkit::seat::pointer::PointerEventKind::Leave;
        let i = bar_index(&self.surfaces, surface)?;
        let (x, y) = ev.position;
        // Off the band (halo's glow, a floating band's shadow rows): no event for the bar, but the
        // hovered block of `dividers` is let go, as on a leave.
        let on = matches!(ev.kind, Leave { .. }) || on_band(self.bar.style, x, y, self.surfaces[i].width, self.bar.config.height);
        let ev = PointerEvent { position: (band_x(self.bar.style, x), y), ..ev.clone() };
        use smithay_client_toolkit::seat::pointer::PointerEventKind::{Enter, Motion};
        let col = match ev.kind {
            _ if !on => None,
            Enter { .. } | Motion { .. } => {
                Some(column_under(ev.position.0, self.surfaces[i].scale, self.fonts.advance(self.surfaces[i].scale)))
            }
            Leave { .. } => None,
            _ => return Some((i, ev)),
        };
        // No grid (a failed draw cleared it): leave the hover alone, so the bar is not asked to
        // repaint over and over from groups it cannot see.
        let Some(groups) = self.surfaces[i].last.as_ref().map(|g| g.groups()) else { return on.then_some((i, ev)) };
        if hover_group(&mut self.bar.hover, self.bar.style, &self.surfaces[i].name, groups, col) {
            self.surfaces[i].last = None; // `draw` skips an unchanged grid
            self.redraw_all();
        }
        on.then_some((i, ev))
    }
}

impl crate::shell::popup::Placement {
    /// The anchor rect moved into a band that sits `inset` px inside its surface from the left
    /// (`halo`) and `top` px from the top (`halo`, `notch`).
    pub fn inside(self, (inset, top): (u32, u32)) -> Self {
        let (inset, top) = (i32::try_from(inset).unwrap_or(0), i32::try_from(top).unwrap_or(0));
        Self { anchor_x: self.anchor_x + inset, bar_height: self.bar_height + top, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The glow around halo's band is not clickable, nor hoverable: left, right and top of it.
    #[test]
    fn a_click_in_the_halo_glow_does_nothing() {
        let (w, h) = (1276, 22);
        let halo = |x, y| on_band(BarStyle::Halo, x, y, w, h);
        assert!(halo(4.0, 4.0) && halo(1271.9, 25.9) && halo(600.0, 10.0), "the band");
        assert!(!halo(3.9, 10.0), "left glow");
        assert!(!halo(1272.0, 10.0), "right glow");
        assert!(!halo(600.0, 3.9), "top glow");
        assert!(!halo(600.0, 26.0), "below the band");
        // Floating's margin lies outside its surface: every other style takes the whole surface it has.
        assert!(on_band(BarStyle::Floating, 0.0, 0.0, w, h));
    }

    /// The notch's surface starts at the output's top: the clock's tab is clickable from its first
    /// row, the bar down to its band's bottom, and the popups hang from that bottom (6 + the bar),
    /// with no shift in x.
    #[test]
    fn the_notch_takes_its_whole_top_and_popups_hang_below_its_band() {
        let notch = |x, y| on_band(BarStyle::Notch, x, y, 1268, 22);
        assert!(notch(600.0, 0.0) && notch(600.0, 27.9) && notch(0.0, 10.0), "the tab, the band");
        assert!(!notch(600.0, 28.0), "below the band");
        assert_eq!(band_x(BarStyle::Notch, 10.0), 10.0);
        let p = crate::shell::popup::Placement { anchor_x: 100, anchor_width: 20, bar_height: 22, width: 50, height: 60 };
        assert_eq!(p.inside(crate::placement::band_offset(BarStyle::Notch)), crate::shell::popup::Placement { bar_height: 28, ..p });
    }

    /// A popup hangs under the band's cells: the anchor moves with the band, in x and down to the band's bottom.
    #[test]
    fn a_popup_anchor_follows_the_band() {
        let p = crate::shell::popup::Placement { anchor_x: 100, anchor_width: 20, bar_height: 22, width: 50, height: 60 };
        assert_eq!((p.inside((0, 0)), p.inside((4, 4))), (p, crate::shell::popup::Placement { anchor_x: 104, bar_height: 26, ..p }));
    }

    /// Halo's cells start 4 px into the surface; every other style's start at its edge.
    #[test]
    fn only_halo_shifts_the_pointer() {
        for style in BarStyle::ALL {
            let want = if style == BarStyle::Halo { 6.0 } else { 10.0 };
            assert_eq!(band_x(style, 10.0), want, "{style:?}");
        }
    }

    use crate::grid::GroupKind;

    fn groups() -> Vec<Group> {
        let g = |kind, start, end| Group { kind, start, end, hue: None };
        vec![g(GroupKind::Workspaces, 1, 4), g(GroupKind::Clock, 5, 9)]
    }

    /// Motions inside one block ask for no repaint; entering, crossing into another block and
    /// leaving each ask for one; the gap between blocks counts as off.
    #[test]
    fn hover_repaints_only_on_group_change() {
        let (groups, mut slot) = (groups(), None);
        let mut moved = |col| hover_group(&mut slot, BarStyle::Dividers, "DP-1", &groups, col);
        assert!(moved(Some(2)), "entering a block");
        assert!(!moved(Some(2)) && !moved(Some(3)) && !moved(Some(1)), "motion inside it");
        assert!(moved(Some(6)), "crossing into the next block");
        assert!(!moved(Some(8)), "motion inside that one");
        assert!(moved(Some(4)), "into the gap between blocks: it leaves the block");
        assert!(!moved(Some(4)) && !moved(Some(0)), "and motion in free space is quiet");
        assert!(moved(Some(2)), "entering again");
        assert!(moved(None), "leaving the bar");
        assert!(!moved(None), "nothing more once left");
    }

    /// Another output's pointer leaving does not clear the block hovered elsewhere.
    #[test]
    fn a_leave_elsewhere_keeps_the_hover() {
        let (groups, mut slot) = (groups(), None);
        assert!(hover_group(&mut slot, BarStyle::Dividers, "DP-2", &groups, Some(2)));
        assert!(!hover_group(&mut slot, BarStyle::Dividers, "DP-1", &groups, None));
        assert_eq!(slot, Some(("DP-2".to_string(), 1)));
    }

    /// No other style follows the pointer: no repaint, and nothing kept.
    #[test]
    fn no_hover_repaint_under_other_styles() {
        let groups = groups();
        for style in BarStyle::ALL.into_iter().filter(|s| *s != BarStyle::Dividers) {
            let mut slot = Some(("DP-1".to_string(), 1));
            for col in [Some(2), Some(6), None] {
                assert!(!hover_group(&mut slot, style, "DP-1", &groups, col), "{style:?}");
            }
            assert_eq!(slot, None, "{style:?} keeps no hover");
        }
    }
}
