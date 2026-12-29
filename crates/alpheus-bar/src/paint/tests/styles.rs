//! Pixel tests over `BarStyle::ALL`: every style paints through its parts, tiny and at scale 2.
//! The per-look tests of each lot live in their own files; the helpers are `bar_shapes`'.

use super::super::*;
use super::bar_shapes::{Painted, background, fonts, powerline_groups, split_grid, two_blocks};
use crate::layout::grid::hue::Hue;
use crate::layout::placement::Placement;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

// ---- every style, through its parts ----

/// A bar narrower than its groups (1, 7, 40 px, groups at cells up to 11): no panic, no write
/// outside the buffer (the Vec's length is the bound; a slice index out of range would panic).
#[test]
fn every_style_paints_a_tiny_bar_without_panic() {
    let roles = Roles::default();
    let groups = powerline_groups(Some(Hue::Blue));
    let mut p = fonts();
    for style in BarStyle::ALL {
        for module_colors in [ModuleColors::Icons, ModuleColors::Pills] {
            for scale in [1, 2] {
                for w in [1u32, 7, 40] {
                    let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height * scale as u32;
                    let mut px = vec![0x11u8; (w * scale as u32 * rows * 4) as usize];
                    let bg = background(style, 0.8, module_colors, &groups);
                    p.paint_bar(&split_grid(5), &roles, &bg, &mut px, (w * scale as u32, rows, scale));
                }
            }
        }
    }
}

/// At scale 2 nothing coloured is painted below the band: under it there is at most the black
/// shadow (premultiplied: r = g = b = 0).
#[test]
fn every_style_paints_at_scale_two_inside_its_band() {
    let roles = Roles::default();
    let groups = powerline_groups(Some(Hue::Blue));
    let mut p = fonts();
    for style in BarStyle::ALL {
        let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
        let bg = background(style, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &split_grid(5), &roles, &bg, 2, rows);
        let (top, bottom) = band_rows(style, s.h, 2);
        assert!(top < bottom && bottom <= s.h, "{style:?}: band {top}..{bottom} of {}", s.h);
        // Halo's glow also lies under its shadow, in the accent: its own test reads those rows.
        for y in if style == BarStyle::Halo { s.h..s.h } else { bottom..s.h } {
            for x in 0..s.w {
                let [r, g, b, _] = s.at(x, y);
                assert_eq!((r, g, b), (0, 0, 0), "{style:?} at ({x}, {y}) below the band");
            }
        }
    }
}

/// The painter's band is the bar and the rest is the style's own shadow (and halo's glow room above): placement and painter
/// agree for every style, at both scales.
#[test]
fn the_band_is_the_bar_under_every_placement() {
    for style in BarStyle::ALL {
        for scale in [1, 2] {
            let surface = Placement::for_style(style, DEFAULT_HEIGHT).surface_height * scale as u32;
            let top = band_top(style) * scale as u32;
            assert_eq!(band_rows(style, surface, scale), (top, top + DEFAULT_HEIGHT * scale as u32), "{style:?} scale {scale}");
        }
    }
}

#[test]
fn pills_applies_where_the_spec_says() {
    let groups = two_blocks(None);
    for style in BarStyle::ALL {
        // floating keeps its pills from before the parts.
        let want = matches!(
            style,
            BarStyle::Islands
                | BarStyle::FloatIslands
                | BarStyle::Capsules
                | BarStyle::Wells
                | BarStyle::Chips
                | BarStyle::Brackets
                | BarStyle::Powerline
                | BarStyle::Floating
        );
        assert_eq!(blocks::pills(&background(style, 0.8, ModuleColors::Pills, &groups)), want, "{style:?}");
        assert!(!blocks::pills(&background(style, 0.8, ModuleColors::Icons, &groups)), "{style:?} without pills");
    }
}
