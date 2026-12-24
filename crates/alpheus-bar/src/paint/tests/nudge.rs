//! Pixel tests of the vertical nudge: rows, shapes and separators drawn eighths of a row off their
//! slot, and the overlay of rows painted over the main ones.

use super::super::*;
use super::support::*;
use crate::layout::grid::style::Style;
use crate::widgets::boxed::{Shape, ShapeKind};
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

/// `b` painted with `distinct()` roles at `scale`, in a box of its cells plus the frame.
fn paint(p: &mut Fonts, b: &Boxed, scale: i32) -> (Vec<u8>, u32, u32, u32, Frame) {
    let (advance, frame) = (p.advance(scale), p.frame(scale));
    let (cols, rows) = b.cells();
    let rh = DEFAULT_HEIGHT * scale as u32;
    let (w, h) = ((f32::from(cols) * advance).ceil() as u32 + frame.extra().0, u32::from(rows) * rh + frame.extra().1);
    let mut px = vec![0x11u8; (w * h * 4) as usize];
    p.paint_boxed(b, &distinct(), &mut px, w, h, rh, scale, FrameInk::Border);
    (px, w, h, rh, frame)
}

fn pixel_at(px: &[u8], w: u32, x: u32, y: u32) -> Rgb {
    let o = ((y * w + x) * 4) as usize;
    Rgb(px[o + 2], px[o + 1], px[o])
}

/// The first and the last physical row inside the frame holding a pixel other than the surface's.
fn ink_span(px: &[u8], w: u32, h: u32, frame: &Frame) -> (u32, u32) {
    let bg = distinct().popup_bg;
    let rows: Vec<u32> =
        (frame.top..h - frame.bottom).filter(|&y| (frame.side + 1..w - frame.side - 1).any(|x| pixel_at(px, w, x, y) != bg)).collect();
    (*rows.first().expect("some ink"), *rows.last().unwrap())
}

fn blank(columns: u16, rows: usize) -> Boxed {
    Boxed { rows: (0..rows).map(|_| text_row(columns, "")).collect(), ..Boxed::default() }
}

fn shape(row: usize, col: u16, width: u16, rows: u16, kind: ShapeKind) -> Shape {
    Shape { row, col, width, rows, kind, glyph: None, nudge: (0, 0) }
}

#[test]
fn a_row_nudged_half_a_row_draws_its_ink_half_a_row_lower() {
    for scale in [1, 2] {
        let mut p = fonts();
        let mut b = blank(8, 4);
        b.rows[1] = text_row(8, " x");
        let (px, w, h, rh, frame) = paint(&mut p, &b, scale);
        let before = ink_span(&px, w, h, &frame);
        b.rows[1].set_nudge(4);
        let (px, w, h, _, frame) = paint(&mut p, &b, scale);
        let after = ink_span(&px, w, h, &frame);
        assert_eq!(after.0, before.0 + rh / 2, "scale {scale}: the top of the ink");
        assert_eq!(after.1, before.1 + rh / 2, "scale {scale}: the bottom of the ink");
    }
}

#[test]
fn a_shape_nudge_moves_each_edge() {
    for scale in [1, 2] {
        let mut p = fonts();
        let mut b = blank(8, 5);
        b.shapes.push(shape(2, 1, 6, 1, ShapeKind::Band));
        let (px, w, h, rh, frame) = paint(&mut p, &b, scale);
        let before = ink_span(&px, w, h, &frame);
        b.shapes[0].nudge = (-4, 0);
        let (px, w, h, _, frame) = paint(&mut p, &b, scale);
        let after = ink_span(&px, w, h, &frame);
        assert_eq!(after.0 + rh / 2, before.0, "scale {scale}: the top rises half a row");
        assert_eq!(after.1, before.1, "scale {scale}: the bottom stays");
    }
}

#[test]
fn a_separator_follows_its_row_s_nudge() {
    for scale in [1, 2] {
        let mut p = fonts();
        let mut b = blank(8, 4);
        b.separators = vec![1];
        let (px, w, h, rh, frame) = paint(&mut p, &b, scale);
        let before = ink_span(&px, w, h, &frame);
        b.rows[1].set_nudge(4);
        let (px, w, h, _, frame) = paint(&mut p, &b, scale);
        let after = ink_span(&px, w, h, &frame);
        assert_eq!(after.0, before.0 + rh / 2, "scale {scale}");
    }
}

#[test]
fn an_overlay_row_paints_over_blank_cells_only() {
    let mut p = fonts();
    let mut b = blank(8, 3);
    b.rows[1] = text_row(8, " x");
    let (plain, w, h, _, frame) = paint(&mut p, &b, 1);
    // A blank overlay row on the same slot leaves everything as it was.
    b.overlay.push((1, text_row(8, "")));
    let (blank_over, ..) = paint(&mut p, &b, 1);
    assert_eq!(blank_over, plain, "blank cells paint nothing: the main row's text stays");
    // A letter elsewhere on the overlay row is added, the main row's ink kept.
    b.overlay[0].1 = text_row(8, "     y");
    let (with_y, ..) = paint(&mut p, &b, 1);
    let x_cols = frame.side..frame.side + p.edge(2);
    let same =
        |a: &[u8], c: &[u8]| (frame.top..h - frame.bottom).all(|y| x_cols.clone().all(|x| pixel_at(a, w, x, y) == pixel_at(c, w, x, y)));
    assert!(same(&plain, &with_y), "the main row's x is untouched");
    assert_ne!(plain, with_y, "the overlay's y is drawn");
}

/// Eighths that do not divide the row: a nudge of -3 raises the ink by ceil(3 * rh / 8) px (9 at
/// scale 1, 17 at scale 2), the floor of a negative shift, not its truncation.
#[test]
fn a_negative_nudge_that_does_not_divide_rounds_away_from_zero() {
    for scale in [1, 2] {
        let mut p = fonts();
        let mut b = blank(8, 4);
        b.rows[2] = text_row(8, " x");
        let (px, w, h, rh, frame) = paint(&mut p, &b, scale);
        let before = ink_span(&px, w, h, &frame);
        b.rows[2].set_nudge(-3);
        let (px, w, h, _, frame) = paint(&mut p, &b, scale);
        let after = ink_span(&px, w, h, &frame);
        assert_eq!(before.0 - after.0, (3 * rh).div_ceil(8), "scale {scale}: the top rises");
    }
}

/// With every nudge 0, the band of row i starts exactly at `frame.top + i * rh`.
#[test]
fn without_nudges_a_row_starts_at_its_slot() {
    for scale in [1, 2] {
        let mut p = fonts();
        let mut b = blank(8, 6);
        for i in [1, 3, 5] {
            b.rows[i] = text_row(8, "");
            b.rows[i].write(0, 8, "", Style::SELECTED);
            (0..8).for_each(|c| {
                b.rows[i].write(c, c + 1, " ", Style::SELECTED);
            });
        }
        let (px, w, _, rh, frame) = paint(&mut p, &b, scale);
        let band = distinct().selection;
        let x = w / 2;
        let starts: Vec<u32> =
            (frame.top..frame.top + 6 * rh).filter(|&y| pixel_at(&px, w, x, y) == band && pixel_at(&px, w, x, y - 1) != band).collect();
        assert_eq!(starts, [frame.top + rh, frame.top + 3 * rh, frame.top + 5 * rh], "scale {scale}");
    }
}

/// A coloured last row nudged up still bleeds down to the same bottom edge as unnudged: the bleed
/// ends at the frame's inset, not at the nudged row's end.
#[test]
fn the_bottom_bleed_reaches_the_same_edge_when_the_last_row_is_nudged() {
    for scale in [1, 2] {
        let mut p = fonts();
        let mut b = blank(8, 3);
        b.rows[2].write(0, 8, "", Style::SELECTED);
        (0..8).for_each(|c| {
            b.rows[2].write(c, c + 1, " ", Style::SELECTED);
        });
        let mut last_band = |b: &Boxed| {
            let (px, w, h, _, frame) = paint(&mut p, b, scale);
            let band = distinct().selection;
            (frame.top..h).rev().find(|&y| pixel_at(&px, w, w / 2, y) == band).expect("the band")
        };
        let flush = last_band(&b);
        b.rows[2].set_nudge(-4);
        assert_eq!(last_band(&b), flush, "scale {scale}");
    }
}
