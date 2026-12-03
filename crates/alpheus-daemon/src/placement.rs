//! Where a bar's layer surface sits, per style.
//!
//! `floating` moves the surface 6 px off the output's top, left and right edges, makes it taller by
//! its shadow and keeps input to the bar, so windows start right under the floating bar and not
//! under its margin. `wings` and `tab` keep the top edge (`tab` narrows the surface by
//! `TAB_INSET` each side, none on an output too narrow for it) and add the shadow rows. Every
//! other style keeps the plain placement, anchored at the top with an exclusive zone the bar's
//! height.
//!
//! Never:
//! - claim more of the screen than the style draws: the exclusive zone follows the bar's own
//!   height, which is what the `at_rest_no_wakeups_under_each_style` and `startup_pss_per_style`
//!   tests exercise for each of the six;
//! - read anything: the style and the output's geometry are handed in.
//!
//! See: docs/features/themes.md ("Bar styles"), docs/measurements.md (the per-style figures).

use alpheus_common::theme::settings::{BarStyle, Shape, Surface};

/// Logical px between a floating bar and the output's top, left and right edges.
pub const FLOAT_MARGIN: u32 = 6;
/// Logical px between a `halo` surface and the output's edges: the glow's room is the rest of
/// `FLOAT_MARGIN`, drawn inside the surface (`HALO_INSET`).
pub const HALO_MARGIN: u32 = 2;
/// Logical px a `halo` band sits inside its surface, off the top, left and right edges, so the
/// band lands exactly where `floating`'s does.
pub const HALO_INSET: u32 = FLOAT_MARGIN - HALO_MARGIN;
/// Logical px of the floating bar's shadow, below it, inside the surface.
pub const FLOAT_SHADOW: u32 = 4;
/// Logical px of `raised`'s deeper shadow.
pub const RAISED_SHADOW: u32 = 6;
/// Logical px a `tab` surface is narrowed by, each side: the band hangs from the top between them.
pub const TAB_INSET: u32 = 48;
/// The least logical width a `tab` band keeps: an output narrower than `2 × TAB_INSET` plus this
/// takes no inset, so the band spans it.
pub const TAB_MIN_WIDTH: u32 = 200;
/// The input region's width, logical px: wider than any output, clipped by the compositor to the
/// surface (its real width is only known after the configure).
pub const INPUT_WIDTH: i32 = 1 << 16;

/// A bar's layer-surface placement, logical px.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Top, right, bottom, left: `LayerSurface::set_margin`'s order.
    pub margin: (i32, i32, i32, i32),
    pub surface_height: u32,
    pub exclusive_zone: i32,
    /// The input region's height from the surface's top; None: the whole surface (the default).
    pub input_height: Option<u32>,
}

fn int(v: u32) -> i32 {
    i32::try_from(v).unwrap_or(i32::MAX)
}

impl Placement {
    /// The placement of a bar `bar_height` logical px tall under `style`, on an output wide enough
    /// for `tab`'s inset (see `for_output`).
    pub fn for_style(style: BarStyle, bar_height: u32) -> Placement {
        Placement::for_output(style, bar_height, None)
    }

    /// The placement on an output `output_width` logical px wide (None: not known yet, wide
    /// enough): only `tab` reads it, taking no inset on an output narrower than
    /// `2 × TAB_INSET + TAB_MIN_WIDTH`.
    pub fn for_output(style: BarStyle, bar_height: u32, output_width: Option<u32>) -> Placement {
        let inset = band_inset(style);
        if style.parts().shape == Shape::Notch {
            let m = int(FLOAT_MARGIN);
            // The surface starts at the top edge so the clock's tab can reach it; the side bands
            // sit `FLOAT_MARGIN` down. The compositor adds no margin above, so the zone counts it.
            let lead = FLOAT_MARGIN.saturating_add(bar_height);
            return Placement {
                margin: (0, m, 0, m),
                surface_height: lead.saturating_add(shadow_rows(style)),
                exclusive_zone: int(lead),
                input_height: Some(lead),
            };
        }
        if matches!(style.parts().shape, Shape::Tab | Shape::Wings) {
            let side = if style.parts().shape == Shape::Tab { tab_inset(output_width) } else { 0 };
            return Placement {
                margin: (0, int(side), 0, int(side)),
                surface_height: bar_height.saturating_add(shadow_rows(style)),
                exclusive_zone: int(bar_height),
                input_height: Some(bar_height),
            };
        }
        if inset > 0 {
            let m = int(HALO_MARGIN);
            Placement {
                margin: (m, m, 0, m),
                // The glow's room above, the band, the shadow below.
                surface_height: inset.saturating_add(bar_height).saturating_add(shadow_rows(style)),
                // Windows start where they do under floating: the compositor adds the margin.
                exclusive_zone: int(inset.saturating_add(bar_height)),
                input_height: Some(inset.saturating_add(bar_height)),
            }
        } else if floats(style) {
            let m = int(FLOAT_MARGIN);
            Placement {
                margin: (m, m, 0, m),
                surface_height: bar_height.saturating_add(shadow_rows(style)),
                // The bar alone: the compositor adds the top margin itself, so windows start just under the floating bar.
                exclusive_zone: int(bar_height),
                input_height: Some(bar_height),
            }
        } else {
            Placement { margin: (0, 0, 0, 0), surface_height: bar_height, exclusive_zone: int(bar_height), input_height: None }
        }
    }
}

/// Whether `style` sits inset from the edges with a shadow row below (floating's placement): the
/// band shapes, the two bands and the notch.
pub(crate) fn floats(style: BarStyle) -> bool {
    matches!(style.parts().shape, Shape::Band | Shape::TwoBands | Shape::Notch)
}

/// Whether `style` has shadow rows below its band: the styles that float, and `wings` and `tab`,
/// which keep the top edge.
pub(crate) fn shadowed(style: BarStyle) -> bool {
    floats(style) || matches!(style.parts().shape, Shape::Wings | Shape::Tab)
}

/// The inset of a `tab` surface on an output `output_width` logical px wide.
fn tab_inset(output_width: Option<u32>) -> u32 {
    match output_width {
        Some(w) if w < 2 * TAB_INSET + TAB_MIN_WIDTH => 0,
        _ => TAB_INSET,
    }
}

/// Logical px a style's band sits inside its surface from the top, left and right: `halo`'s glow
/// room, 0 elsewhere. Placement, painter, opaque region and pointer all read it.
pub(crate) fn band_inset(style: BarStyle) -> u32 {
    if style.parts().surface == Surface::Halo { HALO_INSET } else { 0 }
}

/// Logical px a style's band sits inside its surface from the top: `halo`'s glow room, and the
/// notch's margin (its surface starts at the output's top edge). 0 elsewhere.
pub(crate) fn band_top(style: BarStyle) -> u32 {
    match style.parts().shape {
        Shape::Notch => FLOAT_MARGIN,
        _ => band_inset(style),
    }
}

/// A style's band offset inside its surface, logical px: from the left (and right), and from the
/// top (`band_inset`, `band_top`). The popups' anchors move by it.
pub(crate) fn band_offset(style: BarStyle) -> (u32, u32) {
    (band_inset(style), band_top(style))
}

/// Logical px of shadow below a floating bar: `raised` casts a deeper one. The surface and the
/// painter's band (`painter::band_rows`) both read it, so they agree.
pub(crate) fn shadow_rows(style: BarStyle) -> u32 {
    if style.parts().surface == Surface::Raised { RAISED_SHADOW } else { FLOAT_SHADOW }
}

/// The input region's one rectangle (x, y, width, height), surface-local logical px; None: the
/// default region, the whole surface.
pub fn input_rect(p: &Placement) -> Option<(i32, i32, i32, i32)> {
    p.input_height.map(|h| (0, 0, INPUT_WIDTH, int(h)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The floating bar:
    /// - margin 6 top, left and right;
    /// - the surface the bar plus a 4 px shadow;
    /// - exclusive zone = the bar height (compositors add the 6 px margin themselves);
    /// - input on the bar only.
    #[test]
    fn floating_is_moved_off_the_edges_and_reserves_the_bar_height() {
        let p = Placement::for_style(BarStyle::Floating, 22);
        assert_eq!(p, Placement { margin: (6, 6, 0, 6), surface_height: 26, exclusive_zone: 22, input_height: Some(22) });
        assert_eq!(Placement::for_style(BarStyle::Floating, 30).exclusive_zone, 30);
    }

    #[test]
    fn every_other_style_keeps_todays_placement() {
        for style in [BarStyle::Flat, BarStyle::Islands, BarStyle::Powerline, BarStyle::Underline] {
            let today = Placement { margin: (0, 0, 0, 0), surface_height: 22, exclusive_zone: 22, input_height: None };
            assert_eq!(Placement::for_style(style, 22), today, "{style:?}");
        }
    }

    /// `raised`'s surface is the bar plus 6 px of shadow; the exclusive zone stays the bar.
    #[test]
    fn raised_shadow_is_deeper_and_unreserved() {
        let p = Placement::for_style(BarStyle::Raised, 22);
        assert_eq!((p.surface_height, p.exclusive_zone, p.input_height), (28, 22, Some(22)));
    }

    /// The input region covers the bar, never the shadow; other styles keep the default
    /// (the whole surface, so clicks in the islands gaps still reach the bar's zones).
    #[test]
    fn the_input_region_covers_the_bar_only() {
        assert_eq!(input_rect(&Placement::for_style(BarStyle::Floating, 22)), Some((0, 0, INPUT_WIDTH, 22)));
        assert_eq!(input_rect(&Placement::for_style(BarStyle::Islands, 22)), None);
    }

    fn halo() -> Placement {
        Placement::for_style(BarStyle::Halo, 22)
    }

    /// `halo`: margin 2, the band 4 px inside the surface (so it sits where floating's does), the
    /// surface 4 + bar + 4 tall, input over the band's rows from the top.
    #[test]
    fn halo_band_sits_where_floating_does() {
        assert_eq!(halo(), Placement { margin: (2, 2, 0, 2), surface_height: 30, exclusive_zone: 26, input_height: Some(26) });
        assert_eq!(band_inset(BarStyle::Halo), 4);
        // Surface edge + inset = floating's margin: the band lands on the same pixels.
        assert_eq!(HALO_MARGIN + band_inset(BarStyle::Halo), FLOAT_MARGIN);
        for style in BarStyle::ALL {
            assert_eq!(band_inset(style) > 0, style == BarStyle::Halo, "{style:?}");
        }
    }

    /// Windows start at margin + exclusive zone: the same row as under floating, and the glow's
    /// room above and the shadow below are never reserved.
    #[test]
    fn halo_reserves_no_glow() {
        let (f, h) = (Placement::for_style(BarStyle::Floating, 22), halo());
        assert_eq!(h.margin.0 + h.exclusive_zone, f.margin.0 + f.exclusive_zone);
        assert!(h.exclusive_zone < int(h.surface_height), "the shadow rows are not reserved");
        assert_eq!(input_rect(&h), Some((0, 0, INPUT_WIDTH, 26)));
    }

    /// Floating's placement goes to the band shapes (ghost included), the two bands and the notch;
    /// `raised` alone has a deeper shadow, so a taller surface and the same exclusive zone.
    /// Everything else is plain.
    #[test]
    fn placement_follows_the_shape() {
        use alpheus_common::theme::settings::Shape;
        let floating = Placement::for_style(BarStyle::Floating, 22);
        let plain = Placement::for_style(BarStyle::Flat, 22);
        assert_ne!(floating, plain);
        for style in BarStyle::ALL {
            let parts = style.parts();
            let want_floats = matches!(parts.shape, Shape::Band | Shape::TwoBands | Shape::Notch);
            if parts.shape == Shape::Notch {
                assert_eq!(Placement::for_style(style, 22), notch(), "{style:?}");
                assert_eq!(floats(style), want_floats, "{style:?}");
                continue;
            }
            let mut want = if want_floats { floating } else { plain };
            if matches!(parts.shape, Shape::Wings | Shape::Tab) {
                want = Placement { margin: (0, 0, 0, 0), surface_height: 26, exclusive_zone: 22, input_height: Some(22) };
                if parts.shape == Shape::Tab {
                    want.margin = (0, 48, 0, 48);
                }
            }
            if style == BarStyle::Raised {
                want.surface_height = 22 + RAISED_SHADOW;
            }
            if style == BarStyle::Halo {
                want = halo();
            }
            assert_eq!(Placement::for_style(style, 22), want, "{style:?}");
            assert_eq!(floats(style), want_floats, "{style:?}");
        }
    }

    /// `wings` keeps the top edge at full width, adds the shadow rows, reserves the bar and keeps
    /// input to its rows.
    #[test]
    fn wings_keep_the_top_edge() {
        let p = Placement::for_style(BarStyle::Wings, 22);
        assert_eq!(p, Placement { margin: (0, 0, 0, 0), surface_height: 26, exclusive_zone: 22, input_height: Some(22) });
        assert_eq!(input_rect(&p), Some((0, 0, INPUT_WIDTH, 22)));
    }

    /// `tab` hangs from the top between two insets of 48 px; the surface is the bar and its
    /// shadow, the zone the bar alone, input its rows.
    #[test]
    fn tab_hangs_from_the_top_inset() {
        let p = Placement::for_style(BarStyle::Tab, 22);
        assert_eq!(p, Placement { margin: (0, 48, 0, 48), surface_height: 26, exclusive_zone: 22, input_height: Some(22) });
        assert_eq!(Placement::for_output(BarStyle::Tab, 22, Some(1920)), p);
        assert_eq!(Placement::for_output(BarStyle::Tab, 22, Some(2 * TAB_INSET + TAB_MIN_WIDTH)), p, "just wide enough");
    }

    /// An output narrower than `2 × TAB_INSET + 200` takes no inset: the band spans it.
    #[test]
    fn tab_on_a_narrow_output_spans_it() {
        let narrow = Placement::for_output(BarStyle::Tab, 22, Some(2 * TAB_INSET + TAB_MIN_WIDTH - 1));
        assert_eq!(narrow.margin, (0, 0, 0, 0));
        assert_eq!((narrow.surface_height, narrow.exclusive_zone), (26, 22));
        assert_eq!(Placement::for_output(BarStyle::Tab, 22, Some(200)).margin, (0, 0, 0, 0));
        for style in BarStyle::ALL.into_iter().filter(|s| *s != BarStyle::Tab) {
            assert_eq!(Placement::for_output(style, 22, Some(300)), Placement::for_style(style, 22), "{style:?} ignores the width");
        }
    }

    fn notch() -> Placement {
        Placement::for_style(BarStyle::Notch, 22)
    }

    /// `notch`: the surface starts at the top edge (margin 0 there) so the clock's tab reaches it,
    /// the side bands sit 6 px down; the zone counts that margin because the compositor adds none;
    /// input covers the top 6 + bar rows, never the shadow.
    #[test]
    fn notch_reaches_the_top_edge_and_reserves_its_margin() {
        assert_eq!(notch(), Placement { margin: (0, 6, 0, 6), surface_height: 32, exclusive_zone: 28, input_height: Some(28) });
        assert_eq!(input_rect(&notch()), Some((0, 0, INPUT_WIDTH, 28)));
        assert_eq!(band_top(BarStyle::Notch), FLOAT_MARGIN);
        // Windows start at the row they do under floating: margin 0 + zone 28 = 6 + 22.
        let f = Placement::for_style(BarStyle::Floating, 22);
        assert_eq!(notch().margin.0 + notch().exclusive_zone, f.margin.0 + f.exclusive_zone);
        for style in BarStyle::ALL {
            let want = match style {
                BarStyle::Notch => FLOAT_MARGIN,
                BarStyle::Halo => HALO_INSET,
                _ => 0,
            };
            assert_eq!(band_top(style), want, "{style:?}");
        }
    }
}
