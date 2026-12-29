//! A pointer event on a bar, handed to the band's geometry (`alpheus_bar::input::pointer`).
//!
//! This is the glue between the seat's event and that geometry.
//!
//! An event off the band is not the bar's; one on it is handed on with its x in the band's
//! coordinates. Under `dividers` the block under the pointer is followed (`Bar::hover`): a repaint
//! is asked only when that block changes. The pointer's own events are the only trigger: no timer.

use crate::wayland::App;
use crate::wayland::find::bar_index;
use alpheus_bar::input::pointer::{band_x, hover_group, on_band};
use alpheus_bar::paint::painter::column_under;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::seat::pointer::PointerEvent;

impl App {
    /// The bar `surface` is, and `ev` with its x in the band's coordinates; None: not a bar, or a
    /// press, motion or scroll off the band (halo's glow, a band's shadow rows). An enter, a motion or a leave also moves the
    /// hovered block of `dividers`, and repaints the bar when it changed.
    pub(crate) fn bar_pointer(&mut self, surface: &WlSurface, ev: &PointerEvent) -> Option<(usize, PointerEvent)> {
        use smithay_client_toolkit::seat::pointer::PointerEventKind::Leave;
        use smithay_client_toolkit::seat::pointer::PointerEventKind::{Enter, Motion};
        let i = bar_index(&self.surfaces, surface)?;
        let (x, y) = ev.position;
        // Off the band (halo's glow, a floating band's shadow rows): no event for the bar, but the
        // hovered block of `dividers` is let go, as on a leave.
        let on = matches!(ev.kind, Leave { .. }) || on_band(self.bar.style, x, y, self.surfaces[i].width, self.bar.config.height);
        let ev = PointerEvent { position: (band_x(self.bar.style, x), y), ..ev.clone() };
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
