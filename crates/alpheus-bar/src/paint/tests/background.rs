use super::super::background::*;
use crate::layout::grid::Style;
use crate::layout::grid::{Cell, Group, GroupKind};
use alpheus_common::theme::settings::BarStyle;

const GEOMETRY: BarGeometry = BarGeometry { width: 1280, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false };

// ---- the opaque region ----

#[test]
fn flat_underline_and_powerline_are_opaque_over_the_whole_bar() {
    let groups = [Group { kind: GroupKind::Clock, start: 3, end: 9, hue: None }];
    let mut out = Vec::new();
    for style in [BarStyle::Flat, BarStyle::Underline, BarStyle::Powerline] {
        opaque_rects(style, &groups, &GEOMETRY, &mut out);
        assert_eq!(out, [Rect { x: 0, y: 0, width: 1280, height: 22 }], "{style:?}");
    }
    let scaled = BarGeometry { width: 960, height: 30, advance: 16.8, scale: 2, split: u16::MAX, centred: false };
    opaque_rects(BarStyle::Flat, &groups, &scaled, &mut out);
    assert_eq!(out, [Rect { x: 0, y: 0, width: 960, height: 30 }], "logical px, not physical");
}

/// Floating claims its rounded bar without the corners, in logical px; `geometry.height`
/// is the bar alone, so the shadow below it is never claimed.
#[test]
fn floating_claims_its_bar_without_the_corners_and_never_the_shadow() {
    let mut out = Vec::new();
    let want = [Rect { x: 10, y: 0, width: 1248, height: 22 }, Rect { x: 0, y: 10, width: 1268, height: 2 }];
    opaque_rects(
        BarStyle::Floating,
        &[],
        &BarGeometry { width: 1268, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, want, "radius 10");
    opaque_rects(
        BarStyle::Floating,
        &[],
        &BarGeometry { width: 1268, height: 22, advance: 16.8, scale: 2, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, want, "logical px at scale 2");
    opaque_rects(
        BarStyle::Floating,
        &[],
        &BarGeometry { width: 12, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, [Rect { x: 0, y: 6, width: 12, height: 10 }], "a bar too narrow for its radius: what is left");
}

/// Halo claims its band, 4 px in from the top and the sides, without the corners; never its
/// glow or its shadow.
#[test]
fn halo_claims_its_band_inside_its_glow() {
    let mut out = Vec::new();
    let want = [Rect { x: 14, y: 4, width: 1248, height: 22 }, Rect { x: 4, y: 14, width: 1268, height: 2 }];
    opaque_rects(
        BarStyle::Halo,
        &[],
        &BarGeometry { width: 1276, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, want, "the surface is 8 px wider than the band");
    opaque_rects(
        BarStyle::Halo,
        &[],
        &BarGeometry { width: 1276, height: 22, advance: 16.8, scale: 2, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, want, "logical px at scale 2");
}

/// Islands claim their blocks, inset, without the rounded corners; in
/// logical px at every scale; nothing without a block.
#[test]
fn islands_claim_their_blocks_without_the_corners() {
    let groups = [Group { kind: GroupKind::Clock, start: 10, end: 20, hue: None }];
    // Cells 10..20 at 8 px: x 80..160; rows 2..20; radius 8.
    let want = [Rect { x: 88, y: 2, width: 64, height: 18 }, Rect { x: 80, y: 10, width: 80, height: 2 }];
    let mut out = Vec::new();
    opaque_rects(
        BarStyle::Islands,
        &groups,
        &BarGeometry { width: 1280, height: 22, advance: 8.0, scale: 1, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, want);
    opaque_rects(
        BarStyle::Islands,
        &groups,
        &BarGeometry { width: 640, height: 22, advance: 16.0, scale: 2, split: u16::MAX, centred: false },
        &mut out,
    );
    assert_eq!(out, want, "logical px at scale 2");
    opaque_rects(BarStyle::Islands, &[], &GEOMETRY, &mut out);
    assert_eq!(out, [], "no block, nothing claimed");
    // A block narrower than its corners: the fitted radius, never a negative or a corner claimed.
    let narrow = [Group { kind: GroupKind::Clock, start: 10, end: 12, hue: None }];
    opaque_rects(
        BarStyle::Islands,
        &narrow,
        &BarGeometry { width: 1280, height: 22, advance: 8.0, scale: 1, split: u16::MAX, centred: false },
        &mut out,
    );
    // Cells 10..12: x 80..96, radius min(8, 16 / 2, 18 / 2) = 8: no straight top edge left.
    assert_eq!(out, [Rect { x: 80, y: 10, width: 16, height: 2 }]);
}

/// Ghost is a veil over the wallpaper: no opaque pixel, whatever it holds.
#[test]
fn ghost_claims_no_opaque_region() {
    let groups = [Group { kind: GroupKind::Clock, start: 10, end: 20, hue: None }];
    let mut out = vec![Rect { x: 1, y: 1, width: 1, height: 1 }];
    for scale in [1, 2] {
        let geometry = BarGeometry { width: 1280, height: 22, advance: 8.0 * scale as f32, scale, split: u16::MAX, centred: false };
        opaque_rects(BarStyle::Ghost, &groups, &geometry, &mut out);
        assert_eq!(out, [], "scale {scale}");
    }
}

/// `opaque_rects` reuses `out`: no allocation per frame once it held a bar's rects.
#[test]
fn the_opaque_rects_reuse_their_vector() {
    let mut out = Vec::new();
    opaque_rects(BarStyle::Flat, &[], &GEOMETRY, &mut out);
    let (ptr, cap) = (out.as_ptr(), out.capacity());
    for _ in 0..10 {
        opaque_rects(BarStyle::Underline, &[], &GEOMETRY, &mut out);
    }
    assert_eq!((out.as_ptr(), out.capacity()), (ptr, cap));
}

#[test]
fn cells_become_whole_logical_px_inside_them() {
    let g = BarGeometry { width: 100, height: 22, advance: 8.4, scale: 1, split: u16::MAX, centred: false };
    assert_eq!((g.edge(0), g.edge(1), g.edge(5)), (0, 8, 42));
    assert_eq!(g.inside(1, 5), (8, 42));
    let g2 = BarGeometry { width: 100, height: 22, advance: 16.9, scale: 2, split: u16::MAX, centred: false };
    // Physical 17 and 85: logical 8.5 and 42.5, shrunk to 9 and 42.
    assert_eq!((g2.edge(1), g2.edge(5)), (17, 85));
    assert_eq!(g2.inside(1, 5), (9, 42));
    assert_eq!(g2.inside(5, 5), (43, 43), "an empty run stays empty, never negative");
}

#[test]
fn active_runs_are_the_active_workspace_cells() {
    let c = |style| Cell { ch: ' ', style };
    let cells = [c(Style::NORMAL), c(Style::ACTIVE), c(Style::ACTIVE), c(Style::URGENT), c(Style::ACTIVE)];
    assert_eq!(active_runs(&cells).collect::<Vec<_>>(), [(1, 3), (4, 5)]);
    assert_eq!(active_runs(&[]).count(), 0);
}
