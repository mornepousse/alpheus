//! Pixel tests of the rounded shapes of a `Boxed`.

use super::*;
use crate::list::{Shape, ShapeKind};
use alpheus_common::theme::contrast::ratio;

/// `b` painted with `distinct()` roles at `scale`, in a box of its cells plus the frame.
struct Painted {
    px: Vec<u8>,
    w: u32,
    h: u32,
    rh: u32,
    frame: Frame,
}

impl Painted {
    fn new(p: &mut Fonts, b: &Boxed, scale: i32) -> Painted {
        let (advance, frame) = (p.advance(scale), p.frame(scale));
        let (cols, rows) = b.cells();
        let rh = DEFAULT_HEIGHT * scale as u32;
        let (w, h) = ((f32::from(cols) * advance).ceil() as u32 + frame.extra().0, u32::from(rows) * rh + frame.extra().1);
        let mut px = vec![0x11u8; (w * h * 4) as usize];
        p.paint_boxed(b, &distinct(), &mut px, w, h, rh, scale, FrameInk::Border);
        Painted { px, w, h, rh, frame }
    }

    fn at(&self, x: u32, y: u32) -> Rgb {
        let o = ((y * self.w + x) * 4) as usize;
        Rgb(self.px[o + 2], self.px[o + 1], self.px[o])
    }

    /// The physical rectangle of cells [col, col + width) × rows [row, row + rows).
    fn cells(&self, p: &Fonts, row: u32, col: usize, width: usize, rows: u32) -> ((u32, u32), (u32, u32)) {
        let (f, rh) = (&self.frame, self.rh);
        ((f.side + p.edge(col), f.side + p.edge(col + width)), (f.top + row * rh, f.top + (row + rows) * rh))
    }
}

fn blank(columns: u16, rows: usize) -> Boxed {
    Boxed { rows: (0..rows).map(|_| text_row(columns, "")).collect(), ..Boxed::default() }
}

fn shape(row: usize, col: u16, width: u16, rows: u16, kind: ShapeKind) -> Shape {
    Shape { row, col, width, rows, kind, glyph: None }
}

#[test]
fn a_card_fills_its_cells_with_raised_and_rounds_its_corners() {
    let (mut p, r) = (fonts(), distinct());
    let mut b = blank(20, 6);
    b.shapes.push(shape(1, 5, 10, 4, ShapeKind::Card));
    let s = Painted::new(&mut p, &b, 1);
    let ((x0, x1), (y0, y1)) = s.cells(&p, 1, 5, 10, 4);
    assert_eq!(s.at((x0 + x1) / 2, (y0 + y1) / 2), r.raised, "the card's centre");
    assert_eq!(s.at(x0 + 1, (y0 + y1) / 2), r.raised, "its left edge, mid-height");
    for (x, y) in [(x0, y0), (x1 - 1, y0), (x0, y1 - 1), (x1 - 1, y1 - 1)] {
        assert_eq!(s.at(x, y), r.popup_bg, "the corner ({x}, {y}) is rounded off");
    }
    let ((cx0, _), _) = s.cells(&p, 1, 4, 1, 1);
    assert_eq!(s.at(cx0 + 1, (y0 + y1) / 2), r.popup_bg, "a cell left of the card");
    assert_eq!(s.at((x0 + x1) / 2, y0 - s.rh / 2), r.popup_bg, "a row above the card");
    assert_eq!(s.at((x0 + x1) / 2, y1 + s.rh / 2), r.popup_bg, "a row below the card");
}

#[test]
fn text_on_a_card_keeps_the_card_behind_it() {
    let (mut p, r) = (fonts(), distinct());
    let mut b = blank(20, 6);
    b.rows[3].write(10, 20, " ", Style::NORMAL);
    // A letter cut out of its cell (ink `Tint::Bg`): on a card, cut in the card's colour.
    b.rows[3].write(8, 20, "E", Style { fg: Tint::Bg, bg: Tint::Bg, bold: false });
    b.shapes.push(shape(1, 5, 10, 4, ShapeKind::Card));
    let s = Painted::new(&mut p, &b, 1);
    let ((x0, x1), (y0, y1)) = s.cells(&p, 3, 10, 1, 1);
    assert_eq!(s.at((x0 + x1) / 2, (y0 + y1) / 2), r.raised, "a blank cell over the card");
    let ((x0, x1), (y0, y1)) = s.cells(&p, 3, 8, 1, 1);
    for y in y0..y1 {
        for x in x0..x1 {
            assert_eq!(s.at(x, y), r.raised, "the cut-out letter at ({x}, {y}): the card shows through");
        }
    }
}

#[test]
fn a_chip_takes_its_tint_and_the_band_the_selection() {
    let (mut p, r) = (fonts(), distinct());
    let mut b = blank(20, 6);
    b.shapes.push(shape(1, 2, 6, 1, ShapeKind::Chip(Tint::Pill)));
    b.shapes.push(shape(3, 2, 12, 1, ShapeKind::Band));
    let s = Painted::new(&mut p, &b, 1);
    let ((x0, x1), (y0, y1)) = s.cells(&p, 1, 2, 6, 1);
    assert_eq!(s.at((x0 + x1) / 2, (y0 + y1) / 2), r.pill_bg, "the chip's tint");
    assert_eq!(s.at((x0 + x1) / 2, y0), r.popup_bg, "a chip is inset from its row's top");
    assert_eq!(s.at((x0 + x1) / 2, y1 - 1), r.popup_bg, "and from its bottom");
    let ((x0, x1), (y0, y1)) = s.cells(&p, 3, 2, 12, 1);
    assert_eq!(s.at((x0 + x1) / 2, (y0 + y1) / 2), r.selection, "the band: the selection's fill");
    assert_eq!(s.at((x0 + x1) / 2, y0), r.selection, "the band fills its row");
    assert_eq!(s.at(x0, y0), r.popup_bg, "its corner is rounded off");
}

/// A glyph on a chip stays inside it: the search field's cursor (`▏`, the full line's height)
/// no longer pokes out above or below the field at scale 1, nor at 2.
#[test]
fn a_full_height_glyph_on_a_chip_stays_inside_it() {
    let (mut p, r) = (fonts(), distinct());
    // The cursor, and a box-drawing line and a full block, which reach the bottom too.
    for glyph in ["▏", "│", "█"] {
        let mut b = blank(20, 3);
        b.shapes.push(shape(1, 2, 10, 1, ShapeKind::Chip(Tint::Pill)));
        b.rows[1].write(4, 20, glyph, Style::ACCENT);
        for scale in [1, 2] {
            let s = Painted::new(&mut p, &b, scale);
            let ((x0, x1), (y0, y1)) = s.cells(&p, 1, 4, 1, 1);
            let inset = CHIP_INSET * scale as u32;
            let inked = |ys: std::ops::Range<u32>| {
                ys.flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) != r.popup_bg).count()
            };
            assert!(inked(y0 + inset..y1 - inset) > 0, "scale {scale}, {glyph}: drawn");
            assert_eq!(inked(y0..y0 + inset), 0, "scale {scale}, {glyph}: nothing above the chip");
            assert_eq!(inked(y1 - inset..y1), 0, "scale {scale}, {glyph}: nothing below the chip");
        }
    }
}

/// A pixel rectangle: its x span, its y span (ends exclusive).
type Rect = ((u32, u32), (u32, u32));

/// The fallback the tiles of these tests carry.
const FALLBACK: char = 'X';

/// A 3 × 2 tile on cells 2..5 × rows 1..3 of a blank box, carrying `glyph` (`FALLBACK` behind
/// it) in cyan, at `scale`.
fn tile(p: &mut Fonts, glyph: char, scale: i32) -> (Painted, Rect) {
    let mut b = blank(10, 4);
    b.shapes.push(Shape { glyph: Some((glyph, FALLBACK, Tint::Hue(Hue::Cyan))), ..shape(1, 2, 3, 2, ShapeKind::Tile) });
    let s = Painted::new(p, &b, scale);
    let cells = s.cells(p, 1, 2, 3, 2);
    (s, cells)
}

/// The pixels inside `rect` that differ from the tile's fill.
fn inked(s: &Painted, ((x0, x1), (y0, y1)): Rect, fill: Rgb) -> Vec<(u32, u32)> {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) != fill).collect()
}

/// The glyph's ink is centred in its tile within a pixel, at both scales (the centring rounds
/// half a pixel at most; a pixel more is a drift).
#[test]
fn a_tile_glyph_is_centred_in_its_shape() {
    let (mut p, r) = (fonts(), distinct());
    for scale in [1, 2] {
        let (s, ((x0, x1), (y0, y1))) = tile(&mut p, crate::launcher::tools::catalog::FOLDER, scale);
        // Inside the tile's chip, clear of its rounded corners: only the glyph differs from the fill.
        let inset = 4 * scale as u32;
        let ink = inked(&s, ((x0 + inset, x1 - inset), (y0 + inset, y1 - inset)), r.pill_bg);
        assert!(ink.len() > 10 * scale as usize, "scale {scale}: the glyph is drawn: {} px", ink.len());
        let (lx, hx) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
        let (ly, hy) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
        let (cx, cy) = (f64::from(lx + hx + 1) / 2.0, f64::from(ly + hy + 1) / 2.0);
        let (sx, sy) = (f64::from(x0 + x1) / 2.0, f64::from(y0 + y1) / 2.0);
        assert!((cx - sx).abs() <= 1.0, "scale {scale}: centred across: ink {cx} vs tile {sx}");
        assert!((cy - sy).abs() <= 1.0, "scale {scale}: centred down: ink {cy} vs tile {sy}");
        assert!(ink.iter().any(|&(_, y)| y >= y0 + s.rh), "scale {scale}: the top row alone does not hold the glyph");
    }
}

/// The pixels `b` with its last shape's glyph paints differently from `b` without it.
fn glyph_pixels(p: &mut Fonts, b: &Boxed, scale: i32) -> Vec<(u32, u32)> {
    let mut bare = b.clone();
    if let Some(sh) = bare.shapes.last_mut() {
        sh.glyph = None;
    }
    let (with, without) = (Painted::new(p, b, scale), Painted::new(p, &bare, scale));
    (0..with.h).flat_map(|y| (0..with.w).map(move |x| (x, y))).filter(|&(x, y)| with.at(x, y) != without.at(x, y)).collect()
}

/// The span of `ink` on each axis, ends inclusive.
fn span(ink: &[(u32, u32)]) -> ((u32, u32), (u32, u32)) {
    let xs = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
    (xs, (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap()))
}

/// A tile's glyph is drawn from the same face at a larger size than the text's (the P1 render's
/// tiles: no second font, one `FontSystem`), and a glyph too wide for that keeps the text's
/// size and stays inside the tile's ring.
#[test]
fn a_tile_glyph_is_larger_than_the_text_and_stays_inside_its_tile() {
    let mut p = fonts();
    let wifi = '\u{f05a9}';
    for scale in [1, 2] {
        let mut text = blank(10, 4);
        text.rows[1].write(2, 10, &wifi.to_string(), Style::NORMAL);
        let in_text = Painted::new(&mut p, &text, scale);
        let ((x0, x1), (y0, y1)) = in_text.cells(&p, 1, 2, 1, 1);
        let cell: Vec<(u32, u32)> =
            (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| in_text.at(x, y) != distinct().popup_bg).collect();
        let mut b = blank(10, 4);
        b.shapes.push(Shape { glyph: Some((wifi, FALLBACK, Tint::Hue(Hue::Cyan))), ..shape(1, 2, 3, 2, ShapeKind::Tile) });
        let tile = glyph_pixels(&mut p, &b, scale);
        let (c, t) = (span(&cell), span(&tile));
        let (ch, th) = (c.1.1 - c.1.0 + 1, t.1.1 - t.1.0 + 1);
        assert!(th * 10 >= ch * 14, "scale {scale}: the tile's glyph {th} px tall, the text's {ch}: at least 1.4 times");
        // A tile two cells wide has no room for a zoomed icon: it keeps the text's size.
        for (glyph, cols) in [('☕', 3), (wifi, 3), (crate::launcher::tools::catalog::FOLDER, 3), (wifi, 2), ('☕', 2)] {
            let mut b = blank(10, 4);
            b.shapes.push(Shape { glyph: Some((glyph, FALLBACK, Tint::Hue(Hue::Cyan))), ..shape(1, 2, cols, 2, ShapeKind::Tile) });
            let s = Painted::new(&mut p, &b, scale);
            let ((x0, x1), (y0, y1)) = s.cells(&p, 1, 2, usize::from(cols), 2);
            let e = scale as u32;
            let ((lx, hx), (ly, hy)) = span(&glyph_pixels(&mut p, &b, scale));
            // Inside the ring (one px) with a px to spare, and the chip's inset.
            assert!(lx >= x0 + 2 * e && hx < x1 - 2 * e, "scale {scale}, {glyph:?} in {cols} cells: across {lx}..={hx} in {x0}..{x1}");
            assert!(
                ly >= y0 + (CHIP_INSET + 2) * e && hy < y1 - (CHIP_INSET + 2) * e,
                "scale {scale}, {glyph:?}: down {ly}..={hy} in {y0}..{y1}"
            );
        }
    }
}

#[test]
fn a_wide_glyph_is_drawn_in_a_tile() {
    let (mut p, r) = (fonts(), distinct());
    let wide = '☕';
    assert_eq!(crate::grid::text_width(&wide.to_string()), 2, "a two-cell character");
    let (s, ((x0, x1), (y0, y1))) = tile(&mut p, wide, 2);
    let inset = 4 * 2;
    let ink = inked(&s, ((x0 + inset, x1 - inset), (y0 + inset, y1 - inset)), r.pill_bg);
    assert!(!ink.is_empty(), "the wide glyph is drawn in its tile");
}

#[test]
fn an_icon_no_font_draws_falls_back() {
    let (mut p, r) = (fonts(), distinct());
    let inset = 4 * 2;
    let inner = |((x0, x1), (y0, y1)): Rect| ((x0 + inset, x1 - inset), (y0 + inset, y1 - inset));
    // No face of the dev shell's font folder has an emoji.
    let (s, rect) = tile(&mut p, '🔥', 2);
    let ink = inked(&s, inner(rect), r.pill_bg);
    let (direct, rect) = tile(&mut p, FALLBACK, 2);
    let expected = inked(&direct, inner(rect), r.pill_bg);
    assert!(!expected.is_empty(), "the fallback inks the tile");
    assert_eq!(ink, expected, "the fallback is drawn in the glyph's place, centred the same");
}

#[test]
fn a_shape_narrower_than_twice_its_radius_is_still_rounded() {
    let (mut p, r) = (fonts(), distinct());
    let mut b = blank(6, 3);
    b.shapes.push(shape(0, 2, 1, 3, ShapeKind::Card));
    let s = Painted::new(&mut p, &b, 2);
    let ((x0, x1), (y0, y1)) = s.cells(&p, 0, 2, 1, 3);
    assert!(x1 - x0 < 2 * CARD_RADIUS * 2, "the card is narrower than twice its radius");
    assert_eq!(s.at((x0 + x1) / 2, (y0 + y1) / 2), r.raised, "the card is drawn");
    assert_eq!(s.at(x0, y0), r.popup_bg, "its corner is rounded off, with a smaller radius");
}

#[test]
fn a_cell_with_its_own_background_cuts_its_glyph_in_it() {
    let (mut p, r) = (fonts(), distinct());
    let mut b = blank(20, 6);
    b.rows[3].write(8, 20, "E", Style { fg: Tint::Bg, bg: Tint::Selection, bold: false });
    b.shapes.push(shape(1, 5, 10, 4, ShapeKind::Card));
    let s = Painted::new(&mut p, &b, 1);
    let ((x0, x1), (y0, y1)) = s.cells(&p, 3, 8, 1, 1);
    for y in y0..y1 {
        for x in x0..x1 {
            assert_eq!(s.at(x, y), r.selection, "the cut-out letter at ({x}, {y}): its cell's own background");
        }
    }
}

#[test]
fn a_shape_on_a_card_rounds_onto_the_card() {
    let (mut p, r) = (fonts(), distinct());
    let mut b = blank(20, 6);
    b.shapes.push(shape(0, 1, 18, 6, ShapeKind::Card));
    b.shapes.push(shape(2, 4, 6, 1, ShapeKind::Band));
    let s = Painted::new(&mut p, &b, 1);
    let ((x0, _), (y0, _)) = s.cells(&p, 2, 4, 6, 1);
    assert_eq!(s.at(x0, y0), r.raised, "the band's corner shows the card under it");
}

#[test]
fn a_switch_draws_its_knob_on_the_side_of_its_state() {
    let (mut p, r) = (fonts(), distinct());
    for (on, track) in [(true, r.hues.green), (false, mix(r.fg_dim, r.popup_bg, OFF_TRACK_ALPHA))] {
        let mut b = blank(20, 3);
        b.shapes.push(shape(1, 8, 2, 1, ShapeKind::Switch(on)));
        let s = Painted::new(&mut p, &b, 1);
        let ((x0, x1), (y0, y1)) = s.cells(&p, 1, 8, 2, 1);
        let mid = (x0 + x1) / 2;
        let knob = |xs: std::ops::Range<u32>| xs.clone().any(|x| (y0..y1).any(|y| s.at(x, y) == r.fg));
        let (left, right) = (knob(x0..mid), knob(mid..x1));
        assert_eq!((left, right), (!on, on), "on {on}: the knob on its side");
        let (cy, far) = ((y0 + y1) / 2, if on { x0 + 3 } else { x1 - 4 });
        assert_eq!(s.at(far, cy), track, "on {on}: the track on the other side");
        assert_eq!(s.at(mid, y0), r.popup_bg, "on {on}: the track is shorter than its row");
        assert!((y0..y1).all(|y| s.at(x0 - 1, y) == r.popup_bg && s.at(x1, y) == r.popup_bg), "on {on}: two cells wide");
    }
}

/// The off track stands out of whatever it lies on (the list, the selected row's band, a
/// card) in the Ink theme and the default one: a luminance ratio of at least 1.5 to the surface
/// around it (the theme's frame and separator lines, `border_over`, sit between 1.3 and 1.9;
/// a filled track is a whole shape, so a ratio past the weakest line's reads as one), and the
/// knob, which carries the state, at least 3:1 on its track (WCAG 2's floor for the parts of a
/// control). `pill_bg`, the track before, was 1.09 on Ink's list.
#[test]
fn the_off_track_stands_out_of_the_surface_under_it() {
    let mut p = fonts();
    let ink = alpheus_common::theme::presets::preset("ink").expect("the Ink theme").dark;
    for (theme, r) in [("ink", ink), ("default", Roles::default())] {
        for under in [None, Some(ShapeKind::Band), Some(ShapeKind::Card)] {
            let mut b = blank(20, 3);
            if let Some(kind) = under {
                b.shapes.push(shape(0, 2, 16, 3, kind));
            }
            b.shapes.push(shape(1, 8, 2, 1, ShapeKind::Switch(false)));
            for scale in [1, 2] {
                let (advance, frame) = (p.advance(scale), p.frame(scale));
                let (cols, rows) = b.cells();
                let rh = DEFAULT_HEIGHT * scale as u32;
                let (w, h) = ((f32::from(cols) * advance).ceil() as u32 + frame.extra().0, u32::from(rows) * rh + frame.extra().1);
                let mut px = vec![0x11u8; (w * h * 4) as usize];
                p.paint_boxed(&b, &r, &mut px, w, h, rh, scale, FrameInk::Border);
                let at = |x: u32, y: u32| {
                    let o = ((y * w + x) * 4) as usize;
                    Rgb(px[o + 2], px[o + 1], px[o])
                };
                let (x0, x1) = (frame.side + p.edge(8), frame.side + p.edge(10));
                let cy = frame.top + rh + rh / 2;
                let (track, around, knob) = (at(x1 - 3 * scale as u32, cy), at(x0 - 2, cy), r.fg);
                let what = format!("{theme}, on {under:?}, scale {scale}: track {track:?} on {around:?}");
                assert!(ratio(track, around) >= 1.5, "{what}: {:.2}", ratio(track, around));
                assert!(ratio(knob, track) >= 3.0, "{what}: the knob {:.2}", ratio(knob, track));
            }
        }
    }
}

/// A tool's tile stands out of whatever it lies on (the list, the selected row's band, the
/// detail card) in the Ink theme and the default one, by the off track's measure: its ring at a
/// luminance ratio of at least 1.5 to the surface around it (`pill_bg` alone, the tile before,
/// was 1.09 on Ink's list), and its glyph, in any category hue, at least 3:1 on its fill
/// (WCAG 2's floor for a graphic). A fill light enough to stand out by itself took the glyphs
/// down to 1.5.
#[test]
fn a_tile_stands_out_of_the_surface_under_it() {
    let mut p = fonts();
    let ink = alpheus_common::theme::presets::preset("ink").expect("the Ink theme").dark;
    for (theme, r) in [("ink", ink), ("default", Roles::default())] {
        for under in [None, Some(ShapeKind::Band), Some(ShapeKind::Card)] {
            let mut b = blank(20, 4);
            if let Some(kind) = under {
                b.shapes.push(shape(0, 2, 16, 4, kind));
            }
            b.shapes.push(shape(1, 8, 3, 2, ShapeKind::Tile));
            for scale in [1, 2] {
                let (advance, frame) = (p.advance(scale), p.frame(scale));
                let (cols, rows) = b.cells();
                let rh = DEFAULT_HEIGHT * scale as u32;
                let (w, h) = ((f32::from(cols) * advance).ceil() as u32 + frame.extra().0, u32::from(rows) * rh + frame.extra().1);
                let mut px = vec![0x11u8; (w * h * 4) as usize];
                p.paint_boxed(&b, &r, &mut px, w, h, rh, scale, FrameInk::Border);
                let at = |x: u32, y: u32| {
                    let o = ((y * w + x) * 4) as usize;
                    Rgb(px[o + 2], px[o + 1], px[o])
                };
                let (x0, x1) = (frame.side + p.edge(8), frame.side + p.edge(11));
                let cy = frame.top + 2 * rh;
                let (tile, ring, around) = (at((x0 + x1) / 2, cy), at(x0, cy), at(x0 - 2, cy));
                let what = format!("{theme}, on {under:?}, scale {scale}: ring {ring:?} on {around:?}");
                assert!(ratio(ring, around) >= 1.5, "{what}: {:.2}", ratio(ring, around));
                for hue in [r.hues.red, r.hues.orange, r.hues.yellow, r.hues.green, r.hues.cyan, r.hues.blue, r.hues.purple] {
                    assert!(ratio(hue, tile) >= 3.0, "{what}: a glyph in {hue:?} on the fill {tile:?}: {:.2}", ratio(hue, tile));
                }
            }
        }
    }
}

#[test]
fn no_shape_paints_outside_the_frame() {
    let mut p = fonts();
    let plain = blank(20, 6);
    let mut b = plain.clone();
    b.shapes.push(shape(4, 15, 30, 9, ShapeKind::Card));
    b.shapes.push(shape(5, 18, 2, 1, ShapeKind::Switch(true)));
    b.shapes.push(shape(5, 19, 4, 1, ShapeKind::Chip(Tint::Accent)));
    b.shapes.push(shape(40, 300, 9, 9, ShapeKind::Band));
    b.shapes.push(shape(usize::MAX, u16::MAX, u16::MAX, u16::MAX, ShapeKind::Card));
    for scale in [1, 2] {
        let (with, without) = (Painted::new(&mut p, &b, scale), Painted::new(&mut p, &plain, scale));
        let f = with.frame;
        let mut inside = 0;
        for y in 0..with.h {
            for x in 0..with.w {
                let interior = (f.side..with.w - f.side).contains(&x) && (f.top..with.h - f.bottom).contains(&y);
                let o = ((y * with.w + x) * 4) as usize;
                let same = with.px[o..o + 4] == without.px[o..o + 4];
                if interior {
                    inside += usize::from(!same);
                } else {
                    assert!(same, "scale {scale}: ({x}, {y}) outside the frame's interior was painted");
                }
            }
        }
        assert!(inside > 0, "scale {scale}: the visible part is drawn");
    }
}

#[test]
fn the_masks_are_one_per_radius_and_scale() {
    let mut p = fonts();
    let mut b = blank(30, 8);
    b.shapes.push(shape(0, 1, 12, 3, ShapeKind::Card));
    b.shapes.push(shape(0, 15, 12, 3, ShapeKind::Card));
    for col in [2, 8, 16] {
        b.shapes.push(shape(5, col, 4, 1, ShapeKind::Chip(Tint::Pill)));
    }
    let before = p.corner_masks();
    Painted::new(&mut p, &b, 2);
    assert_eq!(p.corner_masks() - before, 2, "one mask for the cards, one for the chips");
    Painted::new(&mut p, &b, 2);
    assert_eq!(p.corner_masks() - before, 2, "and none more on the next frame");
}
