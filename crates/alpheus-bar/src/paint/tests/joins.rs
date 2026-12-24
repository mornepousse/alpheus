//! Pixel tests of the looks: `powerline`'s joins, `powerline-round`'s caps and
//! `underline`'s lines and glow. The helpers are `bar_shapes`'.

use super::super::*;
use super::bar_shapes::{COLUMNS, Painted, background, fonts, group, opaque, split_grid, two_blocks};
use crate::layout::grid::Grid;
use crate::layout::grid::group::Group;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::placement::FLOAT_SHADOW;
use alpheus_common::theme::contrast::ratio;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

/// Four blocks, two a side with one free joint cell between them (cells 2 and 9); the split is 6.
/// Fills alternate `pill_bg`, `raised`, `pill_bg`, `raised` from the workspaces.
fn joined_groups() -> Vec<Group> {
    vec![
        group(GroupKind::Workspaces, 0, 2, None),
        group(GroupKind::Title, 3, 5, None),
        group(GroupKind::Status, 7, 9, None),
        group(GroupKind::Clock, 10, 12, None),
    ]
}

/// Two blocks of one side show no `bar_bg` between them: at the top row, where the arrow covers
/// nothing, the joint cell holds the next block's fill (the left side's second block, the right
/// side's first from the centre).
#[test]
fn powerline_joins_show_no_bar_between_blocks() {
    let roles = Roles::default();
    let groups = joined_groups();
    let mut p = fonts();
    for scale in [1, 2] {
        let bg = background(BarStyle::Powerline, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &split_grid(6), &roles, &bg, scale, DEFAULT_HEIGHT);
        for (cell, next) in [(2, roles.raised), (9, roles.pill_bg)] {
            // The arrow covers the top row only near its base: the cell's far column is clear of it
            // on the left, its near one on the right.
            let clear = if cell < 6 { s.edge(cell + 1) - 1 } else { s.edge(cell) };
            assert_eq!(s.at(clear, 0), opaque(next), "scale {scale}: joint {cell}, top row in the next block's fill");
            for x in s.edge(cell)..s.edge(cell + 1) {
                for y in 0..s.h {
                    assert_ne!(s.at(x, y), opaque(roles.bar_bg), "scale {scale}: joint {cell}, ({x}, {y}): no bar between blocks");
                }
            }
        }
    }
}

/// The arrow's tip reaches the joint cell's far edge, drawn over the next block: its pixel there
/// is a blend nearer the arrow's fill than the next block's, never the next fill alone.
#[test]
fn powerline_arrow_tip_is_whole() {
    let roles = Roles::default();
    let groups = joined_groups();
    let mut p = fonts();
    let dist = |a: [u8; 4], b: [u8; 4]| (0..3).map(|i| i32::from(a[i]).abs_diff(i32::from(b[i]))).sum::<u32>();
    for scale in [1, 2] {
        let bg = background(BarStyle::Powerline, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &split_grid(6), &roles, &bg, scale, DEFAULT_HEIGHT);
        let y = s.h / 2;
        for (cell, x, from, next) in [(2, s.edge(3) - 1, roles.pill_bg, roles.raised), (9, s.edge(9), roles.raised, roles.pill_bg)] {
            let tip = s.at(x, y);
            assert_ne!(tip, opaque(next), "scale {scale}: joint {cell}: the tip is not cut by the next block");
            assert!(dist(tip, opaque(from)) < dist(tip, opaque(next)), "scale {scale}: joint {cell}: the tip is the arrow's, got {tip:?}");
        }
    }
}

/// Left blocks' arrows point right (wide at their base, narrowing toward the next block), right
/// blocks' point left: near the top row the arrow's fill is present at its base column and gone
/// at its tip column.
#[test]
fn powerline_arrows_point_to_the_centre() {
    let roles = Roles::default();
    let groups = joined_groups();
    let mut p = fonts();
    for scale in [1, 2] {
        let bg = background(BarStyle::Powerline, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &split_grid(6), &roles, &bg, scale, DEFAULT_HEIGHT);
        let y = 3 * scale as u32;
        assert_eq!(s.at(s.edge(2), y), opaque(roles.pill_bg), "scale {scale}: left joint, base column in the workspaces' fill");
        assert_eq!(s.at(s.edge(3) - 1, y), opaque(roles.raised), "scale {scale}: left joint, tip column back to the next block");
        assert_eq!(s.at(s.edge(10) - 1, y), opaque(roles.raised), "scale {scale}: right joint, base column in the clock's fill");
        assert_eq!(s.at(s.edge(9), y), opaque(roles.pill_bg), "scale {scale}: right joint, tip column back to the next block");
    }
}

/// `joined_groups` with hues: the workspaces have none (`pill_bg`), the others blue, green, yellow.
fn round_groups() -> Vec<Group> {
    let mut g = joined_groups();
    for (g, h) in g.iter_mut().zip([None, Some(Hue::Blue), Some(Hue::Green), Some(Hue::Yellow)]) {
        g.hue = h;
    }
    g
}

fn hue_fill(roles: &Roles, hue: Hue) -> [u8; 4] {
    opaque(color(roles, roles.bar_bg, Tint::Hue(hue)))
}

/// Caps bulge toward the centre: a left-side block's cap runs right, over the next block, tapering
/// toward the band's corners; a right-side block's runs left. On the axis the cap's fill reaches
/// into the next block, in the rows near the top it has already given way.
#[test]
fn round_caps_bulge_toward_the_centre() {
    let roles = Roles::default();
    let groups = round_groups();
    let mut p = fonts();
    for scale in [1, 2] {
        let bg = background(BarStyle::PowerlineRound, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &split_grid(6), &roles, &bg, scale, DEFAULT_HEIGHT);
        let (y, top) = (s.h / 2, scale as u32);
        let (ws, title, status, clock) =
            (opaque(roles.pill_bg), hue_fill(&roles, Hue::Blue), hue_fill(&roles, Hue::Green), hue_fill(&roles, Hue::Yellow));
        assert_eq!(s.at(s.edge(2) + 3, y), ws, "scale {scale}: the left cap, on the axis, past the workspaces' edge");
        assert_eq!(s.at(s.edge(2) + 11 * scale as u32 - 2, top), title, "scale {scale}: the left cap has tapered away near the top");
        assert_eq!(s.at(s.edge(3), y), ws, "scale {scale}: the left cap overlaps the next block");
        assert_eq!(s.at(s.edge(10) - 4, y), clock, "scale {scale}: the right cap, on the axis, before the clock's edge");
        assert_eq!(s.at(s.edge(10) - 11 * scale as u32 + 2, top), status, "scale {scale}: the right cap has tapered away near the top");
        assert_eq!(s.at(s.edge(9) - 1, y), clock, "scale {scale}: the right cap overlaps the next block");
    }
}

/// The cap's edge is anti-aliased: some pixel between the cap and what it overlaps is strictly
/// between the two fills, channel by channel.
#[test]
fn round_caps_are_antialiased() {
    let roles = Roles::default();
    let groups = round_groups();
    let mut p = fonts();
    for scale in [1, 2] {
        let bg = background(BarStyle::PowerlineRound, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &split_grid(6), &roles, &bg, scale, DEFAULT_HEIGHT);
        let (cap, next) = (opaque(roles.pill_bg), hue_fill(&roles, Hue::Blue));
        let between = |px: [u8; 4]| px != cap && px != next && (0..3).all(|i| px[i] >= cap[i].min(next[i]) && px[i] <= cap[i].max(next[i]));
        let soft = (s.edge(2)..s.edge(5)).any(|x| (0..s.h / 2).any(|y| between(s.at(x, y))));
        assert!(soft, "scale {scale}: an edge pixel between the two fills");
    }
}

/// The ink of every hued block reads on its fill (3:1) on every preset, dark and light: the glyph is
/// painted in `on_fill` of the block's hue.
#[test]
fn round_blocks_ink_reads_on_their_hue() {
    use alpheus_common::theme::presets::PRESETS;
    let groups = round_groups();
    let mut p = fonts();
    let rgb = |[r, g, b, _]: [u8; 4]| Rgb(r, g, b);
    let mut weak = Vec::new();
    for preset in PRESETS {
        for (half, roles) in [("dark", Some(preset.dark)), ("light", preset.light)] {
            let Some(roles) = roles else { continue };
            let mut grid = split_grid(6);
            for (col, hue) in [(4, Some(Hue::Blue)), (8, Some(Hue::Green)), (11, Some(Hue::Yellow))] {
                grid.write(col, col + 1, "█", hue.map_or(Style::NORMAL, Style::hue));
            }
            let bg = background(BarStyle::PowerlineRound, 0.8, ModuleColors::None, &groups);
            let s = Painted::new(&mut p, &grid, &roles, &bg, 1, DEFAULT_HEIGHT);
            for (col, fill) in [
                (4, color(&roles, roles.bar_bg, Tint::Hue(Hue::Blue))),
                (8, color(&roles, roles.bar_bg, Tint::Hue(Hue::Green))),
                (11, color(&roles, roles.bar_bg, Tint::Hue(Hue::Yellow))),
            ] {
                let ink = rgb(s.at(s.mid(col), s.h / 2));
                if ratio(ink, fill) < 3.0 {
                    weak.push(format!("{} {half} cell {col}: {:.2}", preset.name, ratio(ink, fill)));
                }
            }
        }
    }
    assert!(weak.is_empty(), "ink under 3:1 on its fill: {weak:#?}");
}

/// The active workspace's accent container differs from its (hueless) block under `powerline-round`
/// on every preset, dark and light: the block is `pill_bg`, not `accent`.
#[test]
fn the_active_workspace_stands_out_under_powerline_round() {
    use alpheus_common::theme::presets::PRESETS;
    let groups = round_groups();
    let mut grid = split_grid(6);
    grid.write(1, 2, " ", Style::ACTIVE);
    let mut p = fonts();
    let mut same = Vec::new();
    for preset in PRESETS {
        for (half, roles) in [("dark", Some(preset.dark)), ("light", preset.light)] {
            let Some(roles) = roles else { continue };
            let bg = background(BarStyle::PowerlineRound, 0.8, ModuleColors::Icons, &groups);
            let s = Painted::new(&mut p, &grid, &roles, &bg, 1, DEFAULT_HEIGHT);
            let (cell, block) = (s.at(s.mid(1), s.h / 2), s.at(s.mid(0), s.h / 2));
            assert_eq!(cell, opaque(roles.accent_container), "{} {half}: the active cell keeps its fill", preset.name);
            if cell == block {
                same.push(format!("{} {half}", preset.name));
            }
        }
    }
    assert!(same.is_empty(), "active workspace invisible on its block: {same:?}");
}

/// Two hueless blocks side by side differ (`pill_bg` then `raised`), on every preset.
#[test]
fn hueless_neighbours_stay_distinct_under_powerline_round() {
    use alpheus_common::theme::presets::PRESETS;
    let groups = joined_groups();
    let mut p = fonts();
    for preset in PRESETS {
        for (half, roles) in [("dark", Some(preset.dark)), ("light", preset.light)] {
            let Some(roles) = roles else { continue };
            let bg = background(BarStyle::PowerlineRound, 0.8, ModuleColors::Icons, &groups);
            let s = Painted::new(&mut p, &Grid::empty(COLUMNS), &roles, &bg, 1, DEFAULT_HEIGHT);
            let y = s.h / 2;
            assert_ne!(s.at(s.mid(0), y), s.at(s.mid(4), y), "{} {half}: workspaces and title merge", preset.name);
        }
    }
}

/// Every group carries a two logical px line in its hue (the alternating tone without one), under every
/// module colours setting: the line is the style's mark, not a module colour.
#[test]
fn every_group_is_underlined_in_its_hue() {
    let roles = Roles::default();
    let mut p = fonts();
    for hue in [None, Some(Hue::Blue), Some(Hue::Red)] {
        let groups = two_blocks(hue);
        for mc in [ModuleColors::None, ModuleColors::Icons, ModuleColors::Full, ModuleColors::Pills] {
            for scale in [1, 2] {
                let bg = background(BarStyle::Underline, 0.8, mc, &groups);
                let s = Painted::new(&mut p, &Grid::empty(COLUMNS), &roles, &bg, scale, DEFAULT_HEIGHT);
                let want = hue.map_or_else(|| opaque(roles.accent), |h| hue_fill(&roles, h));
                for y in [s.h - 3 * s.e, s.h - s.e - 1] {
                    assert_eq!(s.at(s.mid(7), y), want, "{hue:?} {mc:?} scale {scale}: the clock's line, row {y}");
                }
                // The workspaces never have a hue.
                assert_eq!(s.at(s.mid(2), s.h - 2 * s.e), opaque(roles.accent), "{hue:?} {mc:?} scale {scale}: the workspaces' line");
                assert_eq!(s.at(s.mid(5), s.h - 2 * s.e), opaque(roles.bar_bg), "{hue:?} {mc:?} scale {scale}: none between the groups");
            }
        }
    }
}

/// The glow above a line fades upward: strongest just over the line, weaker half-way up, and gone
/// (exactly `bar_bg`) from 70 % of the band's height.
#[test]
fn the_glow_fades_upward() {
    let roles = Roles::default();
    let groups = two_blocks(Some(Hue::Blue));
    let mut p = fonts();
    let dist = |a: [u8; 4]| (0..3).map(|i| i32::from(a[i]).abs_diff(i32::from(opaque(roles.bar_bg)[i]))).sum::<u32>();
    for scale in [1, 2] {
        let bg = background(BarStyle::Underline, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &Grid::empty(COLUMNS), &roles, &bg, scale, DEFAULT_HEIGHT);
        let (near, mid, far) =
            (dist(s.at(s.mid(7), s.h - 3 * s.e - 1)), dist(s.at(s.mid(7), s.h * 6 / 10)), s.at(s.mid(7), s.h * 3 / 10 - 1));
        assert!(near > mid && mid > 0, "scale {scale}: {near} over the line, {mid} half-way up");
        assert_eq!(far, opaque(roles.bar_bg), "scale {scale}: nothing at 70 % of the band");
        assert_eq!(s.at(s.mid(7), 0), opaque(roles.bar_bg), "scale {scale}: nothing at the top");
    }
}

/// A workspace visible on another output (`Style::SURFACE`, a `Tint::Pill` background) sits on a
/// `pill_bg` block under islands and powerline: it is painted `raised`, one step up, never
/// `pill_bg` on `pill_bg`. Under flat, underline, floating and ghost it sits on `bar_bg` and keeps `pill_bg`.
#[test]
fn a_visible_workspace_on_a_pill_bg_block_is_raised() {
    let roles = Roles::default();
    let groups = two_blocks(None);
    let mut grid = Grid::empty(COLUMNS);
    grid.write(2, 3, " ", Style::SURFACE);
    let mut p = fonts();
    for scale in [1, 2] {
        for style in [BarStyle::Islands, BarStyle::Powerline] {
            for mc in [ModuleColors::Icons, ModuleColors::Pills] {
                let bg = background(style, 0.8, mc, &groups);
                let s = Painted::new(&mut p, &grid, &roles, &bg, scale, DEFAULT_HEIGHT);
                let y = s.h / 2;
                assert_eq!(s.at(s.mid(2), y), opaque(roles.raised), "{style:?} {mc:?} scale {scale}: the visible workspace raised");
                assert_eq!(s.at(s.mid(3), y), opaque(roles.pill_bg), "{style:?} {mc:?} scale {scale}: its block on pill_bg");
            }
        }
        // A block that is not `pill_bg` (powerline's `raised` neighbour, a pills hue): `pill_bg` shows.
        let mut other = Grid::empty(COLUMNS);
        other.write(7, 8, " ", Style::SURFACE);
        let hued = two_blocks(Some(Hue::Blue));
        for (style, mc, groups) in [(BarStyle::Powerline, ModuleColors::Icons, &groups), (BarStyle::Islands, ModuleColors::Pills, &hued)] {
            let s = Painted::new(&mut p, &other, &roles, &background(style, 0.8, mc, groups), scale, DEFAULT_HEIGHT);
            assert_eq!(s.at(s.mid(7), s.h / 2), opaque(roles.pill_bg), "{style:?} {mc:?} scale {scale}: off pill_bg, pill_bg");
        }
        let ubg = background(BarStyle::Underline, 0.8, ModuleColors::Icons, &groups);
        let u = Painted::new(&mut p, &grid, &roles, &ubg, scale, DEFAULT_HEIGHT);
        assert_eq!(u.at(u.mid(2), 0), opaque(roles.pill_bg), "underline {scale}: on the bar, pill_bg stands out");
        for style in [BarStyle::Flat, BarStyle::Floating] {
            let bg = background(style, 0.8, ModuleColors::Icons, &groups);
            let s = Painted::new(&mut p, &grid, &roles, &bg, scale, DEFAULT_HEIGHT + FLOAT_SHADOW);
            let y = DEFAULT_HEIGHT * s.e / 2;
            assert_eq!(s.at(s.mid(2), y), opaque(roles.pill_bg), "{style:?} scale {scale}: on bar_bg, pill_bg stands out");
            assert_eq!(s.at(s.mid(3), y), opaque(roles.bar_bg), "{style:?} scale {scale}: no block around it");
        }
        // Ghost is a veil on the same floating band: no block, the workspace stands out as there.
        let ghost = background(BarStyle::Ghost, 0.8, ModuleColors::Icons, &groups);
        let s = Painted::new(&mut p, &grid, &roles, &ghost, scale, DEFAULT_HEIGHT + FLOAT_SHADOW);
        assert_eq!(s.at(s.mid(2), DEFAULT_HEIGHT * s.e / 2), opaque(roles.pill_bg), "ghost scale {scale}: pill_bg stands out");
    }
}
