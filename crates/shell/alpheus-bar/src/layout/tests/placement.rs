use super::super::placement::*;
use alpheus_common::theme::settings::style::BarStyle;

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
    use alpheus_common::theme::settings::style::shape::Shape;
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
