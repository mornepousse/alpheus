//! Pixel tests of the split shapes (`float-islands`, `wings`, `tab`): each paints a 12-column bar
//! through `Fonts::paint_bar` into a buffer pre-filled with 0x11, at scales 1 and 2.

use super::super::*;
use super::bar_shapes::{Painted, background, fonts, group, opaque, split_grid, two_blocks};
use crate::layout::grid::group::Group;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::hue::Hue;
use crate::layout::placement::{FLOAT_MARGIN, FLOAT_SHADOW, Placement};
use crate::paint::bar_geometry::{BarGeometry, opaque_rects};
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

const CLEAR: [u8; 4] = [0, 0, 0, 0];
const SPLIT: [BarStyle; 4] = [BarStyle::FloatIslands, BarStyle::Wings, BarStyle::Tab, BarStyle::Notch];

fn paint(p: &mut Fonts, style: BarStyle, groups: &[Group], split: u16, scale: i32, mc: ModuleColors) -> Painted {
    let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
    Painted::new(p, &split_grid(split), &Roles::default(), &background(style, 0.8, mc, groups), scale, rows)
}

/// The band's last physical row.
fn last(s: &Painted) -> u32 {
    (DEFAULT_HEIGHT * s.e) - 1
}

/// Two bands, each from its first block's start to its last block's end (the cells between two
/// blocks of one side inside it), the middle and both ends transparent, a shadow under each band
/// and none under the gap.
#[test]
fn two_bands_leave_the_middle_transparent() {
    let roles = Roles::default();
    // Workspaces and launcher on the left, the clock on the right.
    let groups =
        vec![group(GroupKind::Workspaces, 1, 4, None), group(GroupKind::Launcher, 5, 8, None), group(GroupKind::Clock, 10, 12, None)];
    let mut p = fonts();
    for scale in [1, 2] {
        let s = paint(&mut p, BarStyle::FloatIslands, &groups, 9, scale, ModuleColors::Icons);
        let y = s.h / 2 - FLOAT_SHADOW * s.e / 2;
        for col in [0, 8] {
            assert_eq!(s.at(s.mid(col), y), CLEAR, "scale {scale}: cell {col} is outside both bands");
        }
        for col in [2, 4, 6, 11] {
            assert_eq!(s.at(s.mid(col), y), opaque(roles.bar_bg), "scale {scale}: cell {col} is inside a band");
        }
        let under = last(&s) + 1;
        assert!(s.at(s.mid(2), under)[3] > 0, "scale {scale}: the left band casts a shadow");
        assert!(s.at(s.mid(11) - s.e, under)[3] > 0, "scale {scale}: and the right one");
        assert_eq!(s.at(s.mid(8), under), CLEAR, "scale {scale}: none under the gap");
        assert_eq!(s.at(s.edge(1), 0), CLEAR, "scale {scale}: a rounded corner");
        assert_eq!(s.at(s.edge(12) - 1, last(&s)), CLEAR, "scale {scale}: of every band");
    }
}

/// Wings reach the screen's edges: square there and at the top, only the inner bottom corner
/// round; the middle between them transparent.
#[test]
fn wings_touch_the_screen_edges() {
    let roles = Roles::default();
    let groups = two_blocks(None);
    let mut p = fonts();
    for scale in [1, 2] {
        let s = paint(&mut p, BarStyle::Wings, &groups, 5, scale, ModuleColors::Icons);
        let (right, bottom) = (s.w - 1, last(&s));
        for (x, y) in [(0, 0), (0, bottom), (right, 0), (right, bottom)] {
            assert_eq!(s.at(x, y), opaque(roles.bar_bg), "scale {scale}: ({x}, {y}) is square");
        }
        assert_eq!(s.at(s.edge(4) - 1, 0), opaque(roles.bar_bg), "scale {scale}: the inner top corner is square");
        assert_eq!(s.at(s.edge(4) - 1, bottom), CLEAR, "scale {scale}: the left wing's inner bottom corner is round");
        assert_eq!(s.at(s.edge(6), bottom), CLEAR, "scale {scale}: and the right wing's");
        assert_eq!(s.at(s.mid(5), bottom / 2), CLEAR, "scale {scale}: the gap between them");
        assert_eq!(s.at(s.mid(5), 0), CLEAR, "scale {scale}: down to the top row");
        assert!(s.at(0, bottom + 1)[3] > 0, "scale {scale}: the shadow runs under a square outer corner");
        assert_eq!(s.at(s.edge(4) - 1, bottom + 1), CLEAR, "scale {scale}: and fades under the round one");
    }
}

/// A tab: one band over the whole surface, its top corners square, its bottom ones round, the
/// shadow under it following that silhouette.
#[test]
fn tab_top_corners_are_square() {
    let roles = Roles::default();
    let groups = two_blocks(None);
    let mut p = fonts();
    for scale in [1, 2] {
        let s = paint(&mut p, BarStyle::Tab, &groups, 5, scale, ModuleColors::Icons);
        let (right, bottom) = (s.w - 1, last(&s));
        assert_eq!(s.at(0, 0), opaque(roles.bar_bg), "scale {scale}: top left");
        assert_eq!(s.at(right, 0), opaque(roles.bar_bg), "scale {scale}: top right");
        assert_eq!(s.at(0, bottom), CLEAR, "scale {scale}: bottom left is round");
        assert_eq!(s.at(right, bottom), CLEAR, "scale {scale}: bottom right");
        assert_eq!(s.at(s.mid(5), bottom / 2), opaque(roles.bar_bg), "scale {scale}: one band across the gap");
        assert!(s.at(s.mid(5), bottom + 1)[3] > 0, "scale {scale}: the shadow under it");
        assert_eq!(s.at(0, bottom + 1), CLEAR, "scale {scale}: none under the rounded end");
    }
}

/// With no block, nothing is drawn (every pixel transparent, nothing claimed); with one, only its
/// side has a band.
#[test]
fn split_shapes_with_no_or_one_group() {
    let mut p = fonts();
    let mut rects = Vec::new();
    for style in SPLIT {
        for scale in [1, 2] {
            let s = paint(&mut p, style, &[], 5, scale, ModuleColors::Icons);
            assert!((0..s.h).all(|y| (0..s.w).all(|x| s.at(x, y) == CLEAR)), "{style:?} scale {scale}: no group, nothing drawn");
            let geometry =
                BarGeometry { width: s.w / s.e, height: DEFAULT_HEIGHT, advance: p.advance(scale), scale, split: 5, centred: false };
            opaque_rects(style, &[], &geometry, &mut rects);
            assert!(rects.is_empty(), "{style:?} scale {scale}: nothing claimed");
        }
    }
    let clock = [group(GroupKind::Clock, 6, 10, None)];
    for style in [BarStyle::FloatIslands, BarStyle::Wings, BarStyle::Notch] {
        let s = paint(&mut p, style, &clock, 5, 1, ModuleColors::Icons);
        assert_eq!(s.at(s.mid(2), s.h / 2), CLEAR, "{style:?}: nothing on the empty left side");
        assert_eq!(s.at(s.mid(7), DEFAULT_HEIGHT / 2), opaque(Roles::default().bar_bg), "{style:?}: the clock's band");
    }
    let workspaces = [group(GroupKind::Workspaces, 1, 4, None)];
    for style in [BarStyle::FloatIslands, BarStyle::Wings, BarStyle::Notch] {
        let s = paint(&mut p, style, &workspaces, 12, 1, ModuleColors::Icons);
        assert_eq!(s.at(s.mid(8), s.h / 2), CLEAR, "{style:?}: nothing on the empty right side");
        assert_eq!(s.at(s.mid(2), DEFAULT_HEIGHT / 2), opaque(Roles::default().bar_bg), "{style:?}: the workspaces' band");
    }
}

/// Everything a split shape claims as opaque is opaque in the painted surface, with and without
/// pills, and the claim reaches into the bands.
#[test]
fn every_claimed_opaque_px_of_a_split_shape_is_painted_opaque() {
    let groups = two_blocks(Some(Hue::Blue));
    let mut p = fonts();
    let mut rects = Vec::new();
    for style in SPLIT {
        for mc in [ModuleColors::Icons, ModuleColors::Pills] {
            for scale in [1, 2] {
                let s = paint(&mut p, style, &groups, 5, scale, mc);
                let geometry =
                    BarGeometry { width: s.w / s.e, height: DEFAULT_HEIGHT, advance: p.advance(scale), scale, split: 5, centred: false };
                opaque_rects(style, &groups, &geometry, &mut rects);
                assert!(!rects.is_empty(), "{style:?} {mc:?} scale {scale}: something is claimed");
                for r in &rects {
                    let (x0, y0) = (r.x as u32 * s.e, r.y as u32 * s.e);
                    for y in y0..y0 + r.height as u32 * s.e {
                        for x in x0..x0 + r.width as u32 * s.e {
                            assert_eq!(s.at(x, y)[3], 255, "{style:?} {mc:?} scale {scale}: ({x}, {y}) claimed in {r:?}");
                        }
                    }
                }
                let inside = rects.iter().any(|r| (r.x..r.x + r.width).contains(&(s.mid(2) as i32 / s.e as i32)));
                assert!(inside, "{style:?} {mc:?} scale {scale}: the left band is claimed");
            }
        }
    }
}

/// Pills fill the hued blocks of a split shape's band, as under floating.
#[test]
fn pills_fill_the_hued_blocks_of_the_bands() {
    let roles = Roles::default();
    let groups = two_blocks(Some(Hue::Blue));
    let mut p = fonts();
    let s = paint(&mut p, BarStyle::FloatIslands, &groups, 5, 1, ModuleColors::Pills);
    assert_ne!(s.at(s.mid(8), s.h / 2 - 2), opaque(roles.bar_bg), "the clock's block takes its hue");
    assert_eq!(s.at(s.mid(2), s.h / 2 - 2), opaque(roles.bar_bg), "the workspaces have none");
}

/// A grid whose clock block (cells 5..9) is the notch's centred tab: workspaces on its left, a
/// launcher on its right.
fn notch_groups() -> Vec<Group> {
    vec![group(GroupKind::Workspaces, 1, 4, None), group(GroupKind::Clock, 5, 9, None), group(GroupKind::Launcher, 10, 12, None)]
}

fn notch_paint(p: &mut Fonts, groups: &[Group], centred: bool, scale: i32, mc: ModuleColors) -> Painted {
    let mut grid = split_grid(if centred { 9 } else { 5 });
    if centred {
        grid.set_centred();
    }
    let rows = Placement::for_style(BarStyle::Notch, DEFAULT_HEIGHT).surface_height;
    Painted::new(p, &grid, &Roles::default(), &background(BarStyle::Notch, 0.8, mc, groups), scale, rows)
}

/// The clock's tab reaches the surface's top row, square there; the side bands start 6 logical px
/// down and the rows above them are transparent; the tab's bottom corners are round and it casts a
/// shadow.
#[test]
fn notch_reaches_the_top_edge() {
    let roles = Roles::default();
    let groups = notch_groups();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = notch_paint(&mut p, &groups, true, scale, ModuleColors::Icons);
        let top = FLOAT_MARGIN * s.e;
        let bottom = top + last(&s);
        assert_eq!(s.at(s.mid(7), 0), opaque(roles.bar_bg), "scale {scale}: row 0 of the tab is opaque");
        assert_eq!(s.at(s.edge(5), 0), opaque(roles.bar_bg), "scale {scale}: square top left");
        assert_eq!(s.at(s.edge(9) - 1, 0), opaque(roles.bar_bg), "scale {scale}: square top right");
        for col in [0, 2, 3, 4, 10, 11] {
            assert_eq!(s.at(s.mid(col), 0), CLEAR, "scale {scale}: row 0 elsewhere (cell {col}) is transparent");
            assert_eq!(s.at(s.mid(col), top - 1), CLEAR, "scale {scale}: the margin above a side band (cell {col})");
        }
        assert_eq!(s.at(s.mid(2), top), opaque(roles.bar_bg), "scale {scale}: the side band starts {FLOAT_MARGIN} px down");
        assert_eq!(s.at(s.mid(7), bottom), opaque(roles.bar_bg), "scale {scale}: the tab reaches the band's bottom");
        assert_eq!(s.at(s.edge(5), bottom), CLEAR, "scale {scale}: its bottom corners are round");
        assert_eq!(s.at(s.edge(9) - 1, bottom), CLEAR, "scale {scale}");
        assert!(s.at(s.mid(7), bottom + 1)[3] > 0, "scale {scale}: its shadow");
        assert_eq!(s.at(s.mid(4) + s.e, top + 3 * s.e), CLEAR, "scale {scale}: the gap between a side and the tab");
    }
}

/// With the clock in its side's order (no centred tab: too narrow, or no clock module) the notch is
/// float-islands' two bands, 6 px down.
#[test]
fn notch_without_a_centred_clock_is_two_bands() {
    let groups = two_blocks(None);
    let mut p = fonts();
    for scale in [1, 2] {
        let n = notch_paint(&mut p, &groups, false, scale, ModuleColors::Icons);
        let f = paint(&mut p, BarStyle::FloatIslands, &groups, 5, scale, ModuleColors::Icons);
        // The notch's surface is the floating one with 6 more logical px above.
        let lead = FLOAT_MARGIN * n.e;
        for y in 0..lead {
            assert!((0..n.w).all(|x| n.at(x, y) == CLEAR), "scale {scale}: row {y} above the bands is transparent");
        }
        for y in 0..f.h {
            assert!((0..n.w).all(|x| n.at(x, y + lead) == f.at(x, y)), "scale {scale}: row {y} of the bands matches float-islands");
        }
    }
}

/// Everything the notch claims as opaque is opaque, with its centred tab (which reaches the surface's top)
/// and without.
#[test]
fn every_claimed_opaque_px_of_the_notch_is_painted_opaque() {
    let mut p = fonts();
    let mut rects = Vec::new();
    for (groups, centred) in [(notch_groups(), true), (two_blocks(Some(Hue::Blue)), false)] {
        for scale in [1, 2] {
            let s = notch_paint(&mut p, &groups, centred, scale, ModuleColors::Pills);
            let geometry = BarGeometry {
                width: s.w / s.e,
                height: DEFAULT_HEIGHT,
                advance: p.advance(scale),
                scale,
                split: if centred { 9 } else { 5 },
                centred,
            };
            opaque_rects(BarStyle::Notch, &groups, &geometry, &mut rects);
            assert!(!rects.is_empty(), "centred {centred} scale {scale}: something is claimed");
            for r in &rects {
                let (x0, y0) = (r.x as u32 * s.e, r.y as u32 * s.e);
                for y in y0..y0 + r.height as u32 * s.e {
                    for x in x0..x0 + r.width as u32 * s.e {
                        assert_eq!(s.at(x, y)[3], 255, "centred {centred} scale {scale}: ({x}, {y}) claimed in {r:?}");
                    }
                }
            }
            let top_row = rects.iter().any(|r| r.y == 0);
            assert_eq!(top_row, centred, "centred {centred} scale {scale}: only the tab is claimed from the top row");
        }
    }
}
