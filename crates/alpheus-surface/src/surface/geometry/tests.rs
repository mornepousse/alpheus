use super::*;
use alpheus_common::config::font::FontConfig;
use alpheus_paint::pixels::cell_edge;

const ROW: u32 = 22;

fn fonts() -> Fonts {
    let (p, w) = Fonts::load(&FontConfig::default(), ROW)
        .expect("no monospace font available: run the tests inside `nix develop` (ALPHEUS_POLICES)");
    assert_eq!(w, None, "JetBrainsMono Nerd Font Mono expected (nix develop)");
    p
}

#[test]
fn box_cells_shrinks_to_the_output_and_never_exceeds_it() {
    assert_eq!(box_cells((200, 60)), (87, 26));
    assert_eq!(box_cells((80, 30)), (80, 26));
    assert_eq!(box_cells((60, 20)), (60, 20));
    assert_eq!(box_cells((0, 0)), (0, 0));
}

#[test]
fn the_box_is_87_by_26_cells_on_a_1080p_output_at_scale_1_and_2() {
    // 1920 × 1080 logical px: a 1080p output at scale 1, a 4K one at scale 2.
    let mut f = fonts();
    for scale in [1, 2] {
        let g = geometry(&mut f, (1920, 1080), scale);
        assert_eq!(g.cells, CELLS, "scale {scale}");
        assert_eq!(g.scale, scale);
        assert_eq!(g.row_height, ROW * scale as u32);
        assert!(g.size.0 <= 1920 && g.size.1 <= 1080, "{:?}", g.size);
        // The surface holds the cells and the frame, rounded up to whole logical px.
        let e = scale as u32;
        let (w, h) = (g.size.0 * e, g.size.1 * e);
        assert!(w >= cell_edge(87, g.advance) + g.frame.extra().0 && w < cell_edge(87, g.advance) + g.frame.extra().0 + e + 1, "{w}");
        assert!(h >= 26 * g.row_height + g.frame.extra().1 && h < 26 * g.row_height + g.frame.extra().1 + e, "{h}");
    }
}

#[test]
fn a_small_output_gets_a_box_that_fits_it() {
    // 1366 × 768 at scale 2 is 683 × 384 logical px (the review's case): fewer cells, never beyond.
    let mut f = fonts();
    for (output, scale) in [((683, 384), 2), ((960, 540), 2), ((1366, 768), 1), ((400, 200), 1)] {
        let g = geometry(&mut f, output, scale);
        assert!(g.size.0 <= output.0 && g.size.1 <= output.1, "{output:?} at {scale}: {:?}", g.size);
        assert!(g.cells.0 <= CELLS.0 && g.cells.1 <= CELLS.1);
        assert!(g.cells.0 > 0 && g.cells.1 > 0, "{output:?} at {scale}: the box has cells");
    }
    let g = geometry(&mut f, (683, 384), 2);
    assert!(g.cells.0 < CELLS.0 || g.cells.1 < CELLS.1, "{:?}: shrunk", g.cells);
}

/// The logical px of the centre of cell (`col`, `row`) in the box as painted.
fn centre(g: &BoxGeometry, col: u16, row: u16) -> (f64, f64) {
    let f = g.painted_frame();
    let e = f64::from(g.scale);
    let x = f64::from(f.side) + f64::from(cell_edge(col, g.advance) + cell_edge(col + 1, g.advance)) / 2.0;
    let y = f64::from(f.top) + (f64::from(row) + 0.5) * f64::from(g.row_height);
    (x / e, y / e)
}

#[test]
fn a_press_maps_to_its_cell_and_the_frame_hits_none() {
    let mut f = fonts();
    for scale in [1, 2] {
        let g = geometry(&mut f, (1920, 1080), scale);
        let (x, y) = centre(&g, 10, 5);
        assert_eq!(cell_at(x, y, &g), Some((10, 5)), "scale {scale}");
        let (x, y) = centre(&g, 0, 0);
        assert_eq!(cell_at(x, y, &g), Some((0, 0)));
        let (x, y) = centre(&g, 86, 25);
        assert_eq!(cell_at(x, y, &g), Some((86, 25)));
        let e = f64::from(scale);
        let fr = g.painted_frame();
        let mid_y = f64::from(g.size.1) / 2.0;
        assert_eq!(cell_at(f64::from(fr.side) / 2.0 / e, mid_y, &g), None, "scale {scale}: the left room");
        assert_eq!(cell_at(f64::from(g.size.0) - f64::from(fr.side) / 2.0 / e, mid_y, &g), None, "the right room");
        assert_eq!(cell_at(f64::from(g.size.0) / 2.0, f64::from(fr.top) / 2.0 / e, &g), None, "the top room");
        assert_eq!(cell_at(f64::from(g.size.0) / 2.0, f64::from(g.size.1), &g), None, "past the bottom");
    }
}
