//! Placing the bars: a bar's layer-surface placement, applied on creation and on a restyle.
//!
//! It is applied again when the style (or an output's size) changes it, and the repaint that
//! follows a restyle is here too.
//!
//! Never:
//! - leave a popup hanging from a bar that moves: it is closed before the bar is re-placed;
//! - paint a re-placed bar before its configure (`Surface.placing`).
//!
//! See: `placement.rs` (the placements), docs/features/themes.md ("Bar styles").

use crate::shell::popup::popup_close::PopupClose;
use alpheus_bar::layout::placement::Placement;
use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::LayerSurface;

use crate::wayland::app::App;
use alpheus_bar::layout::placement::input_rect;
use alpheus_base::log::write as log;

/// Applies `p` to `layer`, uncommitted: margin, size, exclusive zone, and the input region (the
/// bar only under floating; the default whole surface otherwise).
pub(in crate::wayland) fn apply_placement(compositor: &CompositorState, layer: &LayerSurface, p: &Placement) {
    let (top, right, bottom, left) = p.margin;
    layer.set_margin(top, right, bottom, left);
    layer.set_size(0, p.surface_height);
    layer.set_exclusive_zone(p.exclusive_zone);
    match input_rect(p) {
        None => layer.set_input_region(None),
        Some((x, y, w, h)) => match Region::new(compositor) {
            Ok(region) => {
                region.add(x, y, w, h);
                // Copied by the request: the region may be destroyed (dropped) right after.
                layer.set_input_region(Some(region.wl_region()));
            }
            Err(e) => log(&format!("input region: {word}", word = alpheus_base::log::error_word(&e))),
        },
    }
}

/// The surface height `Surface.placed_from` keeps while a bar is re-placed from a surface `old`
/// tall to one `new` tall. The configure that answers a placement of the same height (`tab` on an
/// output that turns out narrow: only the margins differ) cannot be told from one that answers the
/// old placement by its height: nothing is held back, so the first configure ends the hold.
fn placed_from(old: u32, new: u32) -> u32 {
    if old == new { u32::MAX } else { old }
}

impl App {
    /// The placement of `output`'s bar: its style's, with the output's logical width (only `tab`
    /// reads it: no inset on an output too narrow for it). An output whose size the compositor has
    /// not told yet counts as wide; `update_output` re-places the bar when the size arrives.
    pub(in crate::wayland) fn bar_placement(&self, output: &wl_output::WlOutput) -> Placement {
        let width = self.outputs.info(output).and_then(|o| o.logical_size).map(|(w, _)| w.max(0) as u32);
        Placement::for_output(self.bar.style, self.bar.config.height, width)
    }

    /// Re-places every bar for the bar's current `style` and its output's size. Called after a
    /// theme reload and when an output's size arrives or changes. A bar whose `Placement` changes
    /// (a switch of shape, or `tab` on an output that turns out narrow) gets its new margin, size,
    /// exclusive zone and input region, and paints again only on the compositor's configure. A
    /// placement of the same surface height (only the margins differ) holds the bar until the
    /// first configure of any height (`placed_from`); the bar never freezes for an echo that
    /// does not come, since the second configure ends the hold whatever it says. A no-op for a bar
    /// already placed right, so it can be called on every reload.
    ///
    /// A popup (menu, tooltip, calendar) is anchored to its bar's surface at the old
    /// size; it is closed before that bar moves, never left hanging from a stale geometry. The
    /// launcher is its own layer surface, not anchored to a bar: it stays open.
    pub(crate) fn apply_bar_placement(&mut self) {
        let wanted: Vec<Placement> = self.surfaces.iter().map(|s| self.bar_placement(&s.output)).collect();
        let moving: Vec<wl_surface::WlSurface> =
            (self.surfaces.iter().zip(&wanted)).filter(|(s, w)| s.placement != **w).map(|(s, _)| s.layer.wl_surface().clone()).collect();
        for parent in &moving {
            if self.popup.hangs_from(parent) {
                self.popup_close(PopupClose::Restyled);
            }
        }
        let App { surfaces, compositor, .. } = self;
        for (s, wanted) in surfaces.iter_mut().zip(wanted).filter(|(s, w)| s.placement != *w) {
            apply_placement(compositor, &s.layer, &wanted);
            s.placed_from = placed_from(s.placement.surface_height, wanted.surface_height);
            s.placement = wanted;
            // Assumption: a configure follows this change: the compositor answers a new margin
            // or size with one (the headless tests pin it on sway); until then `placing` holds
            // the bar's paint.
            s.placing = true;
            s.answered = 0;
            s.last = None;
            s.layer.commit();
        }
    }

    /// A reload changed the bar's shape.
    /// - When the shape changed, every bar is re-placed first (`apply_bar_placement`): margin,
    ///   size, exclusive zone, input region, an open popup on a moved bar closed; each moved bar
    ///   holds its paint until its configure (`Surface.placing`).
    /// - Then every surface is repainted once: the bars that may paint, an open popup, the
    ///   launcher box.
    pub(crate) fn restyle(&mut self, placement: bool) {
        if placement {
            self.apply_bar_placement();
        }
        self.repaint_all();
    }
}

/// Whether a bar is still waiting for its placement after a configure `height` logical px tall.
/// Only a configure that clearly answers the PREVIOUS placement (`previous`, its surface height)
/// keeps the hold: two quick restyles, or a configure already in flight. The placements differ by
/// floating's shadow, so their heights tell them apart. Any other configure ends it: the latest
/// placement's height, 0 (the size left to the client), or a height the compositor clamped or
/// rounded. A bar must never freeze waiting for an exact echo: only the FIRST configure after a
/// placement (`answered`, those already received since it, is 0) can keep it; the second ends it
/// whatever its height, so a compositor that refuses the resize cannot hold the bar.
pub(in crate::wayland) fn still_placing(placing: bool, height: u32, previous: u32, answered: u8) -> bool {
    placing && answered == 0 && height == previous
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A re-placement that keeps the surface's height does not hold the bar for a configure it
    /// cannot recognise; one that changes it still holds it for the old height's configure.
    #[test]
    fn a_replacement_of_the_same_height_ends_its_hold_at_the_first_configure() {
        assert!(!still_placing(true, 26, placed_from(26, 26), 0), "same height: the first configure ends the hold");
        assert!(still_placing(true, 22, placed_from(22, 26), 0), "another height: the old configure keeps it");
        assert!(!still_placing(true, 26, placed_from(22, 26), 0), "and the new one ends it");
    }
}
