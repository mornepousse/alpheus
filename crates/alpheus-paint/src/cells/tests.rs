use super::*;
use crate::pixels::pixel;
use alpheus_common::config::font::FontConfig;

const ROW: u32 = 22;
const BG: Rgb = Rgb(10, 20, 200);
const FG: Rgb = Rgb(250, 250, 10);
const CANVAS: Rgb = Rgb(1, 2, 3);

fn fonts() -> Fonts {
    let (p, w) = Fonts::load(&FontConfig::default(), ROW)
        .expect("no monospace font available: run the tests inside `nix develop` (ALPHEUS_POLICES)");
    assert_eq!(w, None, "JetBrainsMono Nerd Font Mono expected (nix develop)");
    p
}

fn style(bold: bool, underline: bool) -> CellStyle {
    CellStyle { fg: FG, bg: BG, bold, underline }
}

/// A canvas of `size` px filled with `CANVAS`, and the geometry of a grid at `scale`.
fn setup(f: &mut Fonts, scale: i32, size: (u32, u32), origin: (u32, u32)) -> (Vec<u8>, CellGeometry) {
    let mut px = vec![0u8; size.0 as usize * size.1 as usize * 4];
    rect(&mut px, size.0, size.1, (0, size.0), (0, size.1), CANVAS);
    let g = CellGeometry { origin, advance: f.advance(scale), row_height: ROW * scale as u32 };
    (px, g)
}

fn at(px: &[u8], size: (u32, u32), x: u32, y: u32) -> Rgb {
    pixel(px, size.0, x, y).expect("in the buffer")
}

/// The pixel rectangle of cells [col, col + span) on `row`.
fn cell_rect(g: &CellGeometry, col: u16, row: u16, span: u8) -> ((u32, u32), (u32, u32)) {
    let x = (g.origin.0 + cell_edge(col, g.advance), g.origin.0 + cell_edge(col + u16::from(span), g.advance));
    let y0 = g.origin.1 + u32::from(row) * g.row_height;
    (x, (y0, y0 + g.row_height))
}

fn inside(r: ((u32, u32), (u32, u32)), x: u32, y: u32) -> bool {
    (r.0.0..r.0.1).contains(&x) && (r.1.0..r.1.1).contains(&y)
}

fn inked(px: &[u8], size: (u32, u32), r: ((u32, u32), (u32, u32))) -> usize {
    let mut n = 0;
    for y in r.1.0..r.1.1 {
        for x in r.0.0..r.0.1 {
            let p = at(px, size, x, y);
            if p != BG && p != CANVAS {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn a_cell_paints_its_background_inside_its_rectangle_only() {
    let mut f = fonts();
    for scale in [1, 2] {
        let size = (10 * 20 * scale as u32, 4 * ROW * scale as u32);
        let (mut px, g) = setup(&mut f, scale, size, (0, 0));
        f.paint_cell(&mut px, size, &g, 3, 2, 1, ' ', style(false, false));
        let r = cell_rect(&g, 3, 2, 1);
        for y in 0..size.1 {
            for x in 0..size.0 {
                let want = if inside(r, x, y) { BG } else { CANVAS };
                assert_eq!(at(&px, size, x, y), want, "scale {scale} at {x},{y}");
            }
        }
    }
}

#[test]
fn a_glyph_stays_inside_its_cell() {
    let mut f = fonts();
    for scale in [1, 2] {
        let size = (10 * 20 * scale as u32, 4 * ROW * scale as u32);
        let (mut px, g) = setup(&mut f, scale, size, (5, 3));
        f.paint_cell(&mut px, size, &g, 3, 2, 1, 'M', style(false, false));
        let r = cell_rect(&g, 3, 2, 1);
        assert!(inked(&px, size, r) > 10, "scale {scale}: the glyph is drawn");
        for y in 0..size.1 {
            for x in 0..size.0 {
                if !inside(r, x, y) {
                    assert_eq!(at(&px, size, x, y), CANVAS, "scale {scale} at {x},{y}");
                }
            }
        }
    }
}

#[test]
fn bold_inks_more_than_regular() {
    let mut f = fonts();
    for scale in [1, 2] {
        let size = (200 * scale as u32, 2 * ROW * scale as u32);
        let count = |f: &mut Fonts, bold| {
            let (mut px, g) = setup(f, scale, size, (0, 0));
            f.paint_cell(&mut px, size, &g, 1, 0, 1, 'M', style(bold, false));
            inked(&px, size, cell_rect(&g, 1, 0, 1))
        };
        let (regular, bold) = (count(&mut f, false), count(&mut f, true));
        assert!(bold > regular, "scale {scale}: {bold} <= {regular}");
    }
}

#[test]
fn an_underline_is_a_line_at_the_bottom_of_the_cell() {
    let mut f = fonts();
    for scale in [1, 2] {
        let size = (200 * scale as u32, 2 * ROW * scale as u32);
        let (mut px, g) = setup(&mut f, scale, size, (0, 0));
        f.paint_cell(&mut px, size, &g, 1, 0, 1, ' ', style(false, true));
        let r = cell_rect(&g, 1, 0, 1);
        let lines: Vec<u32> = (r.1.0..r.1.1).filter(|&y| (r.0.0..r.0.1).all(|x| at(&px, size, x, y) == FG)).collect();
        assert_eq!(lines.len() as u32, scale as u32, "scale {scale}: one line, max(1, scale) thick");
        assert!(lines.windows(2).all(|w| w[1] == w[0] + 1), "contiguous");
        assert!(lines[0] >= r.1.0 + g.row_height * 2 / 3, "scale {scale}: low in the row");
        assert!(*lines.last().unwrap() < r.1.1, "inside the row");
        // Everything else in the cell is the background.
        for y in r.1.0..r.1.1 {
            if !lines.contains(&y) {
                assert!((r.0.0..r.0.1).all(|x| at(&px, size, x, y) == BG), "row {y}");
            }
        }
    }
}

#[test]
fn a_wide_symbol_spans_two_cells() {
    let mut f = fonts();
    for scale in [1, 2] {
        let size = (10 * 20 * scale as u32, 3 * ROW * scale as u32);
        let (mut px, g) = setup(&mut f, scale, size, (0, 0));
        f.paint_cell(&mut px, size, &g, 2, 1, 2, '\u{f1eb}', style(false, false));
        let r = cell_rect(&g, 2, 1, 2);
        for y in r.1.0..r.1.1 {
            for x in r.0.0..r.0.1 {
                assert_ne!(at(&px, size, x, y), CANVAS, "scale {scale}: background over both cells at {x},{y}");
            }
        }
        for y in 0..size.1 {
            for x in 0..size.0 {
                if !inside(r, x, y) {
                    assert_eq!(at(&px, size, x, y), CANVAS, "nothing outside the two cells");
                }
            }
        }
        assert!(inked(&px, size, r) > 0, "scale {scale}: the symbol is drawn, and may reach the second cell");
    }
}

#[test]
fn nothing_is_painted_outside_the_buffer() {
    let mut f = fonts();
    for scale in [1, 2] {
        let size = (5 * 20 * scale as u32, 2 * ROW * scale as u32);
        let (mut px, g) = setup(&mut f, scale, size, (0, 0));
        let before = px.clone();
        // Past the right edge, past the bottom, and straddling the edge.
        f.paint_cell(&mut px, size, &g, 40, 0, 1, 'M', style(true, true));
        f.paint_cell(&mut px, size, &g, 0, 9, 1, 'M', style(true, true));
        f.paint_cell(&mut px, size, &g, 40, 9, 2, 'M', style(true, true));
        assert_eq!(px, before, "scale {scale}");
        f.paint_cell(&mut px, size, &g, 8, 1, 2, 'M', style(true, true));
        f.paint_cell(&mut px, size, &g, 4, 1, 1, 'M', style(true, true));
        assert_eq!(px.len(), before.len());
    }
}
