//! Pixel tests of the decorations (`decorations.rs`), at scales 1 and 2. The helpers are
//! `bar_shapes`'.

use super::super::*;
use super::bar_shapes::{COLUMNS, Painted, background, fonts, two_blocks};
use crate::layout::grid::Grid;
use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::grid::tint::Tint;
use crate::layout::placement::Placement;
use crate::paint::background::Background;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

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

/// The rows `(top, bottom)` of a stroke `len` logical px tall, centred in the band, at `e`.
fn rows(len: u32, e: u32) -> (u32, u32) {
    let top = (DEFAULT_HEIGHT - len) / 2;
    (top * e, (top + len) * e)
}

/// Rails: a 2 logical px line, 55 % of the band (12 of 22 px), centred in the cell before each
/// group, in the group's hue (`fg_dim` for a group with none).
#[test]
fn rails_stand_before_each_group() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Rails, ModuleColors::Icons, &roles, scale);
        let (top, bottom) = rows(12, s.e);
        for (col, ink) in [(5, hue(&roles)), (0, roles.fg_dim)] {
            let x = s.edge(col) + (s.edge(col + 1) - s.edge(col) - 2 * s.e) / 2;
            for dx in 0..2 * s.e {
                assert_eq!(s.at(x + dx, s.h / 2), opaque_px(ink), "scale {scale}: rail before cell {}", col + 1);
                assert_eq!(s.at(x + dx, top), opaque_px(ink), "scale {scale}: first row");
                assert_eq!(s.at(x + dx, bottom - 1), opaque_px(ink), "scale {scale}: last row");
                assert_eq!(s.at(x + dx, top - 1), opaque_px(roles.bar_bg), "scale {scale}: nothing above");
                assert_eq!(s.at(x + dx, bottom), opaque_px(roles.bar_bg), "scale {scale}: nor below");
            }
            assert_eq!(s.at(x - 1, s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: 2 px thick, left");
            assert_eq!(s.at(x + 2 * s.e, s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: and right");
        }
        assert_eq!(s.at(s.mid(7), s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: nothing inside a group");
    }
}

/// Brackets: a `(` before each group and a `)` after it, 1 logical px, 65 % of the band (14 of
/// 22 px), the hooks bending toward the group.
#[test]
fn brackets_hug_each_group() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Brackets, ModuleColors::Icons, &roles, scale);
        let (top, bottom) = rows(14, s.e);
        let (open, close) = (u32::midpoint(s.edge(5), s.edge(6)), u32::midpoint(s.edge(10), s.edge(11)));
        let (mid, bg) = (s.h / 2, opaque_px(roles.bar_bg));
        for dx in 0..s.e {
            assert_eq!(s.at(open + dx, mid), opaque_px(hue(&roles)), "scale {scale}: the `(` stroke");
            assert_eq!(s.at(close + dx, mid), opaque_px(hue(&roles)), "scale {scale}: the `)` stroke");
        }
        assert_eq!(s.at(open - 1, mid), bg, "scale {scale}: 1 logical px thick");
        assert_eq!(s.at(open + s.e, mid), bg, "scale {scale}: nothing between stroke and group");
        // The hooks: ink along the top row toward the group, none away from it, none above.
        let hook = 3 * s.e - 1;
        assert_ne!(s.at(open + hook, top), bg, "scale {scale}: the `(` hook reaches 3 px right");
        assert_ne!(s.at(close + s.e - 1 - hook, bottom - 1), bg, "scale {scale}: the `)` hook reaches 3 px left");
        assert_eq!(s.at(open - 1, top), bg, "scale {scale}: no hook away from the group");
        assert_eq!(s.at(open + hook, top - 1), bg, "scale {scale}: nothing above");
        assert_eq!(s.at(open, bottom), bg, "scale {scale}: nor below");
        // The group without a hue: `fg_dim`, around the workspaces (cells 1..4).
        assert_eq!(s.at(u32::midpoint(s.edge(0), s.edge(1)), mid), opaque_px(roles.fg_dim), "scale {scale}: no hue");
        assert_eq!(s.at(s.mid(7), mid), bg, "scale {scale}: nothing inside a group");
    }
}

/// The ink the passes really paint (a rail's and a bracket's pixel, ghost's outline) for a group
/// of each hue and for one with none reads on the bar of every light preset: 1.5:1 at least.
#[test]
fn every_stroke_reads_on_light_presets() {
    use super::bar_shapes::group;
    use crate::layout::grid::group_kind::GroupKind;
    use alpheus_common::theme::contrast::ratio;
    let hues = [Hue::Red, Hue::Orange, Hue::Yellow, Hue::Green, Hue::Cyan, Hue::Blue, Hue::Purple];
    // Eight groups, each with a free cell before and after it; the last has no hue.
    let groups: Vec<_> = (0..8u16).map(|k| group(GroupKind::Clock, 2 + 3 * k, 4 + 3 * k, hues.get(usize::from(k)).copied())).collect();
    let grid = Grid::empty(28);
    let mut p = fonts();
    for preset in alpheus_common::theme::presets::PRESETS {
        let Some(r) = preset.light else { continue };
        let mid = |s: &Painted, col: u16| u32::midpoint(s.edge(col), s.edge(col + 1));
        for style in [BarStyle::Rails, BarStyle::Brackets] {
            let bg = background(style, 0.8, ModuleColors::Icons, &groups);
            let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
            let s = Painted::new(&mut p, &grid, &r, &bg, 1, rows);
            for g in &groups {
                let ink = s.at(mid(&s, g.start - 1), s.h / 2);
                let ink = Rgb(ink[0], ink[1], ink[2]);
                assert_ne!(ink, r.bar_bg, "{} {style:?}: a stroke is painted before cell {}", preset.name, g.start);
                assert!(ratio(ink, r.bar_bg) >= 1.5, "{} light {style:?}: {ink:?} reads {:.2}:1", preset.name, ratio(ink, r.bar_bg));
            }
        }
        let bg = background(BarStyle::Ghost, 0.8, ModuleColors::Icons, &groups);
        let rows = Placement::for_style(BarStyle::Ghost, DEFAULT_HEIGHT).surface_height;
        let s = Painted::new(&mut p, &grid, &r, &bg, 1, rows);
        let line = s.at(s.w / 2, 0);
        assert_eq!(line, opaque_px(r.accent), "{}: ghost's outline", preset.name);
        assert!(ratio(r.accent, r.bar_bg) >= 1.5, "{} light: the accent reads {:.2}:1", preset.name, ratio(r.accent, r.bar_bg));
    }
}

/// The clock block of `two_blocks` with an icon first (cell 7, after the block's pad) and a text
/// cell, the workspaces block starting with text.
fn with_icons(clock_icon_style: Style) -> Grid {
    let mut grid = Grid::empty(COLUMNS);
    grid.write(2, COLUMNS, "12", Style::NORMAL);
    grid.write(7, COLUMNS, "\u{f0349}", clock_icon_style);
    grid.write(8, COLUMNS, "x", Style::NORMAL);
    grid
}

fn chips(p: &mut Fonts, mc: ModuleColors, grid: &Grid, roles: &Roles, scale: i32) -> Painted {
    let groups = two_blocks(Some(Hue::Blue));
    let bg = background(BarStyle::Chips, 0.8, mc, &groups);
    Painted::new(p, grid, roles, &bg, scale, Placement::for_style(BarStyle::Chips, DEFAULT_HEIGHT).surface_height)
}

/// A chip is `pill_bg` rounded at radius 6; its icon cell sits in a square of the group's hue from
/// the chip's left edge to the icon cell's right edge, the glyph inked on that hue.
#[test]
fn chips_icon_sits_on_its_hue() {
    let roles = Roles::default();
    let (mut p, grid) = (fonts(), with_icons(Style::hue(Hue::Blue)));
    for scale in [1, 2] {
        let s = chips(&mut p, ModuleColors::Icons, &grid, &roles, scale);
        let top = blocks::ISLAND_INSET * s.e;
        assert_eq!(s.at(s.mid(6), top + 3 * s.e), opaque_px(hue(&roles)), "scale {scale}: the pad is in the square");
        assert_eq!(
            s.at(s.edge(8) - 1, top + 3 * s.e),
            opaque_px(hue(&roles)),
            "scale {scale}: the square reaches the icon cell's right edge"
        );
        assert_eq!(s.at(s.edge(8), top + 3 * s.e), opaque_px(roles.pill_bg), "scale {scale}: and stops there");
        assert_eq!(s.at(s.edge(6), top), opaque_px(roles.bar_bg), "scale {scale}: the chip's corner is rounded over the square");
        let ink = blocks::on_fill(&roles, hue(&roles));
        let lit = (s.edge(7)..s.edge(8)).any(|x| (0..s.h).any(|y| s.at(x, y) == opaque_px(ink)));
        assert!(lit, "scale {scale}: the glyph is inked with on_fill of the hue");
    }
}

/// The text part is the chip's own `pill_bg`, even under pills, where the text takes the hue.
#[test]
fn chips_text_on_pill_bg() {
    let roles = Roles::default();
    let mut grid = with_icons(Style::hue(Hue::Blue));
    grid.write(8, COLUMNS, "\u{2588}", Style::hue(Hue::Blue));
    let mut p = fonts();
    for mc in [ModuleColors::Icons, ModuleColors::Pills] {
        for scale in [1, 2] {
            let s = chips(&mut p, mc, &grid, &roles, scale);
            let y = s.h / 2;
            assert_eq!(s.at(s.mid(9), y), opaque_px(roles.pill_bg), "{mc:?} scale {scale}: the text part's fill");
            assert_eq!(s.at(s.edge(10) - 1, y), opaque_px(roles.pill_bg), "{mc:?} scale {scale}: up to the chip's end");
        }
    }
    let s = chips(&mut p, ModuleColors::Pills, &grid, &roles, 1);
    let inked = (s.edge(8)..s.edge(9)).any(|x| (0..s.h).any(|y| s.at(x, y) == opaque_px(hue(&roles))));
    assert!(inked, "under pills the text takes the hue");
}

/// A group that starts with text (the workspaces) has no square; an icon in a state keeps its
/// colour on the chip, with no square either.
#[test]
fn a_group_without_icon_gets_no_square() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = chips(&mut p, ModuleColors::Icons, &with_icons(Style::hue(Hue::Blue)), &roles, scale);
        assert_eq!(s.at(s.mid(1), s.h / 2), opaque_px(roles.pill_bg), "scale {scale}: the workspaces' first cell");
        let y = s.h / 2;
        let warn = chips(&mut p, ModuleColors::Icons, &with_icons(Style::WARN), &roles, scale);
        assert_eq!(warn.at(warn.mid(6), y), opaque_px(roles.pill_bg), "scale {scale}: a state's icon has no square");
    }
}

fn dots(p: &mut Fonts, grid: &Grid, roles: &Roles, scale: i32) -> Painted {
    let groups = two_blocks(Some(Hue::Blue));
    let bg = background(BarStyle::Dots, 0.8, ModuleColors::Icons, &groups);
    Painted::new(p, grid, roles, &bg, scale, Placement::for_style(BarStyle::Dots, DEFAULT_HEIGHT).surface_height)
}

/// The pixels of cell `col` that are not `bar_bg`, farther than `r` physical px from the cell's
/// centre (the band's middle row): none when only a disc of that radius is drawn there.
fn ink_beyond(s: &Painted, col: u16, r: u32, bar_bg: Rgb) -> usize {
    let cx = i64::from(s.mid(col));
    let band = i64::from(DEFAULT_HEIGHT * s.e);
    let mut n = 0;
    for x in s.edge(col)..s.edge(col + 1) {
        // The middle rows only: the band's rounded ends are not `bar_bg` either.
        for y in (band / 4) as u32..(band * 3 / 4) as u32 {
            let d = (((i64::from(x) - cx).pow(2) + (i64::from(y) - band / 2).pow(2)) as f64).sqrt();
            if d > f64::from(r) + 1.0 && s.at(x, y) != opaque_px(bar_bg) {
                n += 1;
            }
        }
    }
    n
}

/// A hued group's icon is a disc of 0.4 × the band's height (22 px: 8, an even count of logical
/// px), centred in the icon's cell, in the group's hue; the glyph is not drawn. A group with no
/// hue keeps its glyph.
#[test]
fn dots_replace_the_icon() {
    let roles = Roles::default();
    let mut grid = with_icons(Style::hue(Hue::Blue));
    grid.write(1, COLUMNS, "\u{f0349}", Style::NORMAL);
    let mut p = fonts();
    for scale in [1, 2] {
        let s = dots(&mut p, &grid, &roles, scale);
        let (x, y) = (s.mid(7), DEFAULT_HEIGHT * s.e / 2);
        assert_eq!(s.at(x, y), opaque_px(hue(&roles)), "scale {scale}: the disc's centre");
        assert_eq!(s.at(x + 4 * s.e + 1, y), opaque_px(roles.bar_bg), "scale {scale}: beyond its radius of 4 logical px");
        assert_eq!(s.at(x, y - 4 * s.e - 1), opaque_px(roles.bar_bg), "scale {scale}: above");
        assert_ne!(s.at(x + 4 * s.e - 1, y - 1), opaque_px(roles.bar_bg), "scale {scale}: its edge is inside radius 4");
        assert_eq!(ink_beyond(&s, 7, 4 * s.e, roles.bar_bg), 0, "scale {scale}: the glyph is not drawn");
        assert!(ink_beyond(&s, 1, 4 * s.e, roles.bar_bg) > 0, "scale {scale}: a group with no hue keeps its glyph");
        let soft =
            (x - 4 * s.e..x + 4 * s.e).any(|px| ![opaque_px(roles.bar_bg), opaque_px(hue(&roles))].contains(&s.at(px, y - 4 * s.e + 1)));
        assert!(soft, "scale {scale}: anti-aliased");
    }
}

/// A group of three hued modules (the resources': RAM, CPU, temperature) gets three discs, each in
/// its icon's own hue, and none of the glyphs is drawn.
#[test]
fn every_module_icon_becomes_a_dot() {
    let roles = Roles::default();
    let hues = [Hue::Blue, Hue::Green, Hue::Red];
    let mut grid = Grid::empty(COLUMNS);
    for (i, h) in hues.into_iter().enumerate() {
        grid.write(7 + i as u16, COLUMNS, "\u{f0349}", Style::hue(h));
    }
    let mut p = fonts();
    for scale in [1, 2] {
        let s = dots(&mut p, &grid, &roles, scale);
        let y = DEFAULT_HEIGHT * s.e / 2;
        let inks: Vec<Rgb> = hues.iter().map(|h| color(&roles, roles.bar_bg, Tint::Hue(*h))).collect();
        assert!(inks[0] != inks[1] && inks[1] != inks[2] && inks[0] != inks[2], "the check bites only with three colours");
        for (i, ink) in inks.iter().enumerate() {
            let col = 7 + i as u16;
            assert_eq!(s.at(s.mid(col), y), opaque_px(*ink), "scale {scale}: disc {i}'s centre in its own hue");
            assert_eq!(ink_beyond(&s, col, 4 * s.e, roles.bar_bg), 0, "scale {scale}: icon {i}'s glyph is not drawn");
        }
    }
}

/// An icon in a state (warn): its dot is the state's colour, not the hue.
#[test]
fn a_warn_state_colours_the_dot() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = dots(&mut p, &with_icons(Style::WARN), &roles, scale);
        assert_eq!(s.at(s.mid(7), DEFAULT_HEIGHT * s.e / 2), opaque_px(color(&roles, roles.bar_bg, Tint::Warn)), "scale {scale}");
    }
}

/// Counts this thread's allocations: the dots pass is measured against floating's, whose text
/// pass is the same.
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! { pub static COUNT: Cell<usize> = const { Cell::new(0) }; }

    pub struct Counting;

    // SAFETY: every call is forwarded to `System`; the counter is a plain thread-local `Cell`.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            COUNT.with(|c| c.set(c.get() + 1));
            // SAFETY: the caller's contract is `System`'s.
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            // SAFETY: the caller's contract is `System`'s.
            unsafe { System.dealloc(p, l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            COUNT.with(|c| c.set(c.get() + 1));
            // SAFETY: the caller's contract is `System`'s.
            unsafe { System.realloc(p, l, n) }
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            COUNT.with(|c| c.set(c.get() + 1));
            // SAFETY: the caller's contract is `System`'s.
            unsafe { System.alloc_zeroed(l) }
        }
    }
}

#[global_allocator]
static ALLOCATOR: counting::Counting = counting::Counting;

/// A second paint of a bar of dots allocates no more than floating's: the skipped columns live on
/// the stack, and the disc reuses the cached mask.
#[test]
fn dots_allocate_nothing_per_paint() {
    let roles = Roles::default();
    let grid = with_icons(Style::hue(Hue::Blue));
    let mut p = fonts();
    let groups = two_blocks(Some(Hue::Blue));
    let rows = Placement::for_style(BarStyle::Dots, DEFAULT_HEIGHT).surface_height;
    let (w, h) = (1000u32, rows);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut count = |style| {
        let bg = background(style, 0.8, ModuleColors::Icons, &groups);
        p.paint_bar(&grid, &roles, &bg, &mut px, (w, h, 1));
        let before = counting::COUNT.with(std::cell::Cell::get);
        p.paint_bar(&grid, &roles, &bg, &mut px, (w, h, 1));
        counting::COUNT.with(std::cell::Cell::get) - before
    };
    let (floating, dots) = (count(BarStyle::Floating), count(BarStyle::Dots));
    assert!(dots <= floating, "dots paint allocates {dots} times, floating {floating}");
}

fn neighbours() -> Vec<Group> {
    use super::bar_shapes::group;
    use crate::layout::grid::group_kind::GroupKind;
    vec![group(GroupKind::Workspaces, 1, 4, None), group(GroupKind::Clock, 5, 9, Some(Hue::Blue)), group(GroupKind::Status, 11, 13, None)]
}

fn dividers(p: &mut Fonts, roles: &Roles, hovered: Option<u16>, scale: i32) -> Painted {
    let groups = neighbours();
    let bg = Background { hovered, ..background(BarStyle::Dividers, 0.8, ModuleColors::Icons, &groups) };
    Painted::new(p, &Grid::empty(14), roles, &bg, scale, Placement::for_style(BarStyle::Dividers, DEFAULT_HEIGHT).surface_height)
}

/// Dividers: a 1 logical px `border` hairline centred in the cell between two adjacent groups,
/// the band's height less 6 px at each end; none where the groups are not neighbours (the free
/// space between the sides), and no fill behind a group.
#[test]
fn dividers_sit_between_groups() {
    let roles = Roles::default();
    let mut p = fonts();
    let ink = opaque_px(roles.border_over(roles.bar_bg));
    for scale in [1, 2] {
        let s = dividers(&mut p, &roles, None, scale);
        let x = s.edge(4) + (s.edge(5) - s.edge(4) - s.e) / 2;
        for dx in 0..s.e {
            for y in [6 * s.e, s.h / 2, (DEFAULT_HEIGHT - 6) * s.e - 1] {
                assert_eq!(s.at(x + dx, y), ink, "scale {scale}: hairline at row {y}");
            }
            assert_eq!(s.at(x + dx, 6 * s.e - 1), opaque_px(roles.bar_bg), "scale {scale}: 6 px short of the top");
            assert_eq!(s.at(x + dx, (DEFAULT_HEIGHT - 6) * s.e), opaque_px(roles.bar_bg), "scale {scale}: and of the bottom");
        }
        assert_eq!(s.at(x - 1, s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: 1 logical px thick");
        assert_eq!(s.at(x + s.e, s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: and no more");
        for col in [9, 10] {
            assert_eq!(s.at(s.mid(col), s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: no divider in cell {col}, groups apart");
        }
        assert_eq!(s.at(s.mid(2), s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: no fill behind a group at rest");
    }
}

/// The hovered group is a `pill_bg` block in the islands rows, rounded; the others and the
/// hairlines stay.
#[test]
fn the_hovered_group_is_a_pill_block() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = dividers(&mut p, &roles, Some(5), scale);
        let top = blocks::ISLAND_INSET * s.e;
        assert_eq!(s.at(s.mid(7), s.h / 2), opaque_px(roles.pill_bg), "scale {scale}: the hovered group");
        assert_eq!(s.at(s.mid(7), top), opaque_px(roles.pill_bg), "scale {scale}: from the islands' first row");
        assert_eq!(s.at(s.mid(7), top - 1), opaque_px(roles.bar_bg), "scale {scale}: not above it");
        assert_eq!(s.at(s.edge(5), top), opaque_px(roles.bar_bg), "scale {scale}: rounded");
        assert_eq!(s.at(s.mid(2), s.h / 2), opaque_px(roles.bar_bg), "scale {scale}: another group is untouched");
        let other = dividers(&mut p, &roles, Some(3), scale);
        assert_eq!(other.at(other.mid(7), other.h / 2), opaque_px(roles.bar_bg), "scale {scale}: no group starts at 3");
    }
    // Any other style ignores it.
    let groups = neighbours();
    for style in BarStyle::ALL
        .into_iter()
        .filter(|s| *s != BarStyle::Dividers && s.parts().shape == alpheus_common::theme::settings::style::shape::Shape::Band)
    {
        let (bg, still) = (
            background(style, 0.8, ModuleColors::Icons, &groups),
            Background { hovered: Some(5), ..background(style, 0.8, ModuleColors::Icons, &groups) },
        );
        let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
        let (a, b) =
            (Painted::new(&mut p, &Grid::empty(14), &roles, &bg, 1, rows), Painted::new(&mut p, &Grid::empty(14), &roles, &still, 1, rows));
        assert!((0..a.w).all(|x| (0..a.h).all(|y| a.at(x, y) == b.at(x, y))), "{style:?} ignores a hover");
    }
}
