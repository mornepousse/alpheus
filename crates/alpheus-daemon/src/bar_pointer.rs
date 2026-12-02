//! A pointer event on a bar, in the band's own coordinates.
//!
//! `halo` keeps `placement::HALO_INSET` px of glow room around its band inside the surface, so the
//! event's surface-local x is that much to the right of the band's cells; every other style has no
//! inset and the event is handed on as it came.

use crate::placement::band_inset;
use crate::wayland::App;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::seat::pointer::PointerEvent;

/// `x` moved from the surface's to the band's origin under `style`.
pub(crate) fn band_x(style: alpheus_common::theme::settings::BarStyle, x: f64) -> f64 {
    x - f64::from(band_inset(style))
}

/// Whether a surface-local point (logical px) is on the band of a `surface_width` wide bar
/// `bar_height` tall under `style`: under halo the glow around it is not part of the bar, as
/// floating's margin is not.
pub(crate) fn on_band(style: alpheus_common::theme::settings::BarStyle, x: f64, y: f64, surface_width: u32, bar_height: u32) -> bool {
    let inset = f64::from(band_inset(style));
    let band_width = f64::from(surface_width) - 2.0 * inset;
    x >= inset && x < inset + band_width && y >= inset && y < inset + f64::from(bar_height)
}

impl App {
    /// The bar `surface` is, and `ev` with its x in the band's coordinates; None: not a bar, or a
    /// press, motion or scroll in halo's glow.
    pub(crate) fn bar_pointer(&self, surface: &WlSurface, ev: &PointerEvent) -> Option<(usize, PointerEvent)> {
        use smithay_client_toolkit::seat::pointer::PointerEventKind::Leave;
        let i = self.index(surface)?;
        let (x, y) = ev.position;
        if !matches!(ev.kind, Leave { .. }) && !on_band(self.bar.style, x, y, self.surfaces[i].width, self.bar.config.height) {
            return None;
        }
        Some((i, PointerEvent { position: (band_x(self.bar.style, x), y), ..ev.clone() }))
    }
}

impl crate::popup::Placement {
    /// The anchor rect moved into a band that sits `inset` px inside its surface (`halo`).
    pub fn inside(self, inset: u32) -> Self {
        let inset = i32::try_from(inset).unwrap_or(0);
        Self { anchor_x: self.anchor_x + inset, bar_height: self.bar_height + inset, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::theme::settings::BarStyle;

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

    /// A popup hangs under the band's cells: the anchor moves with the band, in x and down to the band's bottom.
    #[test]
    fn a_popup_anchor_follows_the_band() {
        let p = crate::popup::Placement { anchor_x: 100, anchor_width: 20, bar_height: 22, width: 50, height: 60 };
        assert_eq!((p.inside(0), p.inside(4)), (p, crate::popup::Placement { anchor_x: 104, bar_height: 26, ..p }));
    }

    /// Halo's cells start 4 px into the surface; every other style's start at its edge.
    #[test]
    fn only_halo_shifts_the_pointer() {
        for style in BarStyle::ALL {
            let want = if style == BarStyle::Halo { 6.0 } else { 10.0 };
            assert_eq!(band_x(style, 10.0), want, "{style:?}");
        }
    }
}
