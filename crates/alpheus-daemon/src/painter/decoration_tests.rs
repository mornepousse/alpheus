//! Pixel tests of the decorations of lot 4 (`decorations.rs`), at scales 1 and 2. The helpers are
//! `shape_tests`'.

use super::shape_tests::{COLUMNS, Painted, background, fonts, two_blocks};
use super::*;
use crate::config::DEFAULT_HEIGHT;
use crate::grid::{Grid, Hue, Style, Tint};
use crate::placement::Placement;
use alpheus_common::theme::settings::{BarStyle, ModuleColors};
use alpheus_common::theme::{Rgb, Roles};

/// `style`'s empty bar, the clock block in blue, painted at `scale`.
fn bar(p: &mut Fonts, style: BarStyle, mc: ModuleColors, roles: &Roles, scale: i32) -> Painted {
    let groups = two_blocks(Some(Hue::Blue));
    let bg = background(style, 0.8, mc, &groups);
    let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
    Painted::new(p, &Grid::empty(COLUMNS), roles, &bg, scale, rows)
}

fn opaque_px(Rgb(r, g, b): Rgb) -> [u8; 4] {
    [r, g, b, 255]
}

fn hue(roles: &Roles) -> Rgb {
    color(roles, roles.bar_bg, Tint::Hue(Hue::Blue))
}

/// A capsule is its hue at 18 % over `bar_bg`; a group with no hue is `pill_bg`; between them the
/// band shows, and a capsule is inset from the band's top as an island is.
#[test]
fn capsules_are_tinted_by_their_hue() {
    let roles = Roles::default();
    let want = surfaces::tint(hue(&roles), roles.bar_bg, 0.18);
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Capsules, ModuleColors::Icons, &roles, scale);
        let y = s.h / 2 - 3 * s.e;
        assert_eq!(s.at(s.mid(7), y), opaque_px(want), "scale {scale}: the clock's capsule");
        assert_eq!(s.at(s.mid(2), y), opaque_px(roles.pill_bg), "scale {scale}: no hue: pill_bg");
        assert_eq!(s.at(s.mid(5), y), opaque_px(roles.bar_bg), "scale {scale}: the band between");
        let above = blocks::ISLAND_INSET * s.e - 1;
        assert_eq!(s.at(s.mid(7), above), opaque_px(roles.bar_bg), "scale {scale}: inset from the band's top");
        assert_eq!(s.at(s.edge(6), blocks::ISLAND_INSET * s.e), opaque_px(roles.bar_bg), "scale {scale}: rounded corner");
    }
}

/// Under pills a capsule is filled with the full hue.
#[test]
fn pills_fill_capsules_with_the_full_hue() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Capsules, ModuleColors::Pills, &roles, scale);
        assert_eq!(s.at(s.mid(7), s.h / 2 - 3 * s.e), opaque_px(hue(&roles)), "scale {scale}");
        assert_eq!(s.at(s.mid(2), s.h / 2 - 3 * s.e), opaque_px(roles.pill_bg), "scale {scale}: no hue, no pills fill");
    }
}

fn sum(px: [u8; 4]) -> u32 {
    px[..3].iter().map(|c| u32::from(*c)).sum()
}

/// The band is `pill_bg`; a well is `bar_bg` darkened by 35 %, darker than the band.
#[test]
fn wells_are_darker_than_the_band() {
    let roles = Roles::default();
    let well = decorations::well_fill(&roles);
    assert_eq!(
        well,
        Rgb(
            (f32::from(roles.bar_bg.0) * 0.65).round() as u8,
            (f32::from(roles.bar_bg.1) * 0.65).round() as u8,
            (f32::from(roles.bar_bg.2) * 0.65).round() as u8
        )
    );
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Wells, ModuleColors::Icons, &roles, scale);
        let y = s.h / 2 - 3 * s.e;
        assert_eq!(s.at(s.mid(5), y), opaque_px(roles.pill_bg), "scale {scale}: the band");
        for col in [2, 7] {
            assert_eq!(s.at(s.mid(col), y), opaque_px(well), "scale {scale}: well {col}");
        }
        assert!(sum(s.at(s.mid(7), y)) < sum(s.at(s.mid(5), y)), "scale {scale}: darker than the band");
        // Under pills a hued well takes its hue.
        let pills = bar(&mut p, BarStyle::Wells, ModuleColors::Pills, &roles, scale);
        assert_eq!(pills.at(pills.mid(7), y), opaque_px(hue(&roles)), "scale {scale}: pills");
    }
}

/// The well's top 2 logical px are shaded, darkest on its first row, fading to the plain fill; a
/// rounded corner is not shaded outside its arc.
#[test]
fn wells_top_rows_are_shaded() {
    let roles = Roles::default();
    let well = decorations::well_fill(&roles);
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Wells, ModuleColors::Icons, &roles, scale);
        let top = blocks::ISLAND_INSET * s.e;
        let x = s.mid(7);
        let col: Vec<u32> = (0..2 * s.e + 2).map(|k| sum(s.at(x, top + k))).collect();
        let plain = sum(opaque_px(well));
        assert!(col[0] < col[1] || s.e > 1, "scale {scale}: {col:?}");
        assert!(col.windows(2).all(|w| w[0] <= w[1]), "scale {scale}: rising to the plain fill: {col:?}");
        assert!(col[0] < plain, "scale {scale}: the first row is shaded: {col:?}");
        assert_eq!(col[2 * s.e as usize], plain, "scale {scale}: the shade stops after 2 logical px: {col:?}");
        assert_eq!(s.at(s.edge(6), top), opaque_px(roles.pill_bg), "scale {scale}: the corner outside the arc keeps the band");
    }
}

/// A cell background (the active workspace) stays inside its block under both styles: nothing
/// above or below the inset rows, as under islands.
#[test]
fn cell_backgrounds_stay_inside_their_blocks() {
    let roles = Roles::default();
    let groups = two_blocks(None);
    let mut grid = Grid::empty(COLUMNS);
    grid.write(2, 4, " ", Style::ACTIVE);
    let mut p = fonts();
    for (style, around) in [(BarStyle::Capsules, roles.bar_bg), (BarStyle::Wells, roles.pill_bg)] {
        for scale in [1, 2] {
            let bg = background(style, 0.8, ModuleColors::Icons, &groups);
            let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
            let s = Painted::new(&mut p, &grid, &roles, &bg, scale, rows);
            let top = blocks::ISLAND_INSET * s.e;
            assert_eq!(s.at(s.mid(2), s.h / 2 - 3 * s.e), opaque_px(roles.accent_container), "{style:?} scale {scale}: the cell");
            assert_eq!(s.at(s.mid(2), top - 1), opaque_px(around), "{style:?} scale {scale}: not above its block");
        }
    }
}
