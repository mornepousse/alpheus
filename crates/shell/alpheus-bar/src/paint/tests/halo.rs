//! Pixel tests of `halo` (`halo.rs`), at scales 1 and 2. The helpers are `bar_shapes`'.

use super::super::*;
use super::bar_shapes::{COLUMNS, Painted, background, fonts, two_blocks};
use crate::layout::grid::Grid;
use crate::layout::placement::Placement;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

/// `style`'s empty bar painted at `scale` on the surface its placement gives it.
fn bar(p: &mut Fonts, style: BarStyle, scale: i32) -> Painted {
    let groups = two_blocks(None);
    let bg = background(style, 0.8, ModuleColors::Icons, &groups);
    let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
    Painted::new(p, &Grid::empty(COLUMNS), &Roles::default(), &bg, scale, rows)
}

/// The halo's band is floating's, shifted by the inset: every opaque pixel of floating's band is
/// the same pixel of halo's, 4 logical px down and right.
#[test]
fn halo_band_sits_where_floating_does() {
    let mut p = fonts();
    for scale in [1, 2] {
        let (halo, floating) = (bar(&mut p, BarStyle::Halo, scale), bar(&mut p, BarStyle::Floating, scale));
        let inset = 4 * halo.e;
        assert_eq!(halo.w, floating.w + 2 * inset, "scale {scale}: the surface is wider by the insets");
        assert_eq!(halo.h, floating.h + inset, "scale {scale}: and taller by the glow's room above");
        for y in 0..DEFAULT_HEIGHT * floating.e {
            for x in 0..floating.w {
                let f = floating.at(x, y);
                if f[3] == 255 {
                    assert_eq!(halo.at(x + inset, y + inset), f, "scale {scale} at ({x}, {y})");
                }
            }
        }
    }
}

/// The glow is the accent at alpha 0.4 on the band's edge, falling to nothing 4 logical px out:
/// along a row beside the band, along a column above it, and (with the shadow over it) below it.
#[test]
fn halo_glow_fades_outward() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Halo, scale);
        let inset = 4 * s.e;
        let (mid_y, mid_x) = (inset + DEFAULT_HEIGHT * s.e / 2, s.w / 2);
        // Left of the band: alpha rises toward it, none beyond the reach, the accent premultiplied.
        let side: Vec<u8> = (0..inset).map(|x| s.at(x, mid_y)[3]).collect();
        assert!(side.windows(2).all(|w| w[0] < w[1]), "scale {scale}: strictly rising toward the band {side:?}");
        assert!((80..=102).contains(&side[side.len() - 1]), "scale {scale}: about 0.4 at the edge: {side:?}");
        let edge = s.at(inset - 1, mid_y);
        let a = u32::from(edge[3]);
        assert_eq!(edge[0], ((u32::from(roles.accent.0) * a + 127) / 255) as u8, "scale {scale}: accent, premultiplied");
        // Above it, the same fall; the right side mirrors the left.
        let top: Vec<u8> = (0..inset).map(|y| s.at(mid_x, y)[3]).collect();
        assert!(top.windows(2).all(|w| w[0] < w[1]), "scale {scale}: above: {top:?}");
        assert_eq!(s.at(s.w - 1 - 3, mid_y), s.at(3, mid_y), "scale {scale}: symmetric");
        // Below the band the shadow lies over the glow: more opaque than the glow alone there.
        let below = u32::from(s.at(mid_x, inset + DEFAULT_HEIGHT * s.e)[3]);
        let shadow = (floating::SHADOW_ALPHA * 255.0).round() as u32;
        let glow = u32::from(edge[3]); // the same distance out, 0.5 px
        assert!(below > glow && below < shadow + glow, "scale {scale}: the shadow over the glow, not added to it: {below}");
        // Beside a rounded corner the glow is far weaker than beside the straight edge: it follows the silhouette.
        assert!(s.at(inset - 1, inset)[3] < edge[3] / 2, "scale {scale}: the glow follows the rounded silhouette");
    }
}

/// Moving the bar in place leaves nothing of its old position: the left and right room holds only
/// glow (alpha at most 0.4), never a block of the bar.
#[test]
fn halo_room_holds_only_glow() {
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Halo, scale);
        let inset = 4 * s.e;
        for y in 0..s.h {
            for x in (0..inset).chain(s.w - inset..s.w) {
                assert!(s.at(x, y)[3] <= 103, "scale {scale} at ({x}, {y}) = {:?}", s.at(x, y));
            }
        }
    }
}

#[test]
#[allow(clippy::float_cmp, reason = "inside and past its reach the glow is the constant 0.4 or 0.0")]
fn the_glow_alpha_falls_linearly_to_zero() {
    assert_eq!(halo::glow_alpha(0.0, 4.0), 0.4);
    assert_eq!(halo::glow_alpha(-3.0, 4.0), 0.4, "inside: the full glow, under the band");
    assert!((halo::glow_alpha(2.0, 4.0) - 0.2).abs() < 1e-6);
    assert_eq!(halo::glow_alpha(4.0, 4.0), 0.0);
    assert_eq!(halo::glow_alpha(9.0, 4.0), 0.0);
    assert_eq!(halo::glow_alpha(1.0, 0.0), 0.0, "no room, no glow");
}

/// A surface no wider than its insets, or shorter than the glow's room, paints without a panic.
#[test]
fn a_halo_surface_narrower_than_its_insets_does_not_panic() {
    let (roles, mut p) = (Roles::default(), fonts());
    let groups = two_blocks(None);
    let bg = background(BarStyle::Halo, 0.8, ModuleColors::Icons, &groups);
    for scale in [1, 2] {
        for w in 0..=9u32 {
            for h in [0u32, 1, 3, 4, 5, 9, 30] {
                let mut px = vec![0x11u8; (w * h * 4) as usize];
                p.paint_bar(&Grid::empty(COLUMNS), &roles, &bg, &mut px, (w, h, scale));
            }
        }
    }
}
