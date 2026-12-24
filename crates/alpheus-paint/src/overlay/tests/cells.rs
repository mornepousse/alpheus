use crate::border::frame::Frame;
use crate::overlay::cells::{box_size, cell_under, cell_under_fitted, output_cells};

/// A frame as the workstation's font measures it at scale 1 (8.25 px cells, 22 px rows).
fn frame1() -> Frame {
    Frame { side: 4, top: 7, bottom: 6, stroke: 1, radius: 6 }
}

#[test]
fn output_cells_counts_whole_cells_at_any_scale() {
    assert_eq!(output_cells(1920, 1080, 8.25, 22, 1), (232, 49));
    assert_eq!(output_cells(1920, 1080, 16.5, 44, 2), (232, 49), "same logical size, scale 2");
    assert_eq!(output_cells(1920, 1080, 8.25, 0, 1).1, 0, "no row height: no rows, no division by zero");
}

#[test]
fn box_size_adds_the_frame_to_the_cells() {
    let f = frame1();
    assert_eq!(box_size(60, 15, 8.25, 22, 1, &f), (503, 343), "495 + 8, 330 + 13");
    assert_eq!(box_size(61, 15, 8.125, 22, 1, &f), (504, 343), "495.625 px: the last column is never cut");
    let f2 = Frame { side: 8, top: 14, bottom: 12, stroke: 2, radius: 12 };
    assert_eq!(box_size(60, 15, 16.5, 44, 2, &f2), (503, 343), "logical px at scale 2");
    assert_eq!(box_size(60, 15, 8.25, 22, 0, &f), (503, 343), "scale 0 treated as 1");
    assert_eq!(box_size(0, 0, 8.25, 22, 1, &f), (8, 13), "no cells: the frame alone");
}

#[test]
fn cell_under_counts_from_the_frames_inner_margin() {
    let f = frame1();
    let cells = (60, 15);
    assert_eq!(cell_under(104.0, 52.0, 1, 8.25, 22, &f, cells), Some((12, 2)), "(104 - 4) / 8.25, (52 - 7) / 22");
    assert_eq!(cell_under(4.0, 7.0, 1, 8.25, 22, &f, cells), Some((0, 0)), "the very first pixel of the first cell");
    assert_eq!(cell_under(3.5, 30.0, 1, 8.25, 22, &f, cells), None, "left margin: no cell");
    assert_eq!(cell_under(30.0, 6.5, 1, 8.25, 22, &f, cells), None, "top margin: no cell");
    assert_eq!(cell_under(-3.0, -1.0, 1, 8.25, 22, &f, cells), None, "outside the surface");
    assert_eq!(cell_under(4.0 + 60.0 * 8.25, 30.0, 1, 8.25, 22, &f, cells), None, "right margin: past the last column");
    assert_eq!(cell_under(100.0, 7.0 + 15.0 * 22.0, 1, 8.25, 22, &f, cells), None, "bottom margin: past the last row");
    assert_eq!(cell_under(4.0 + 59.9 * 8.25, 7.0 + 14.9 * 22.0, 1, 8.25, 22, &f, cells), Some((59, 14)), "the last cell");
    let f2 = Frame { side: 8, top: 14, bottom: 12, stroke: 2, radius: 12 };
    assert_eq!(cell_under(104.0, 52.0, 2, 16.5, 44, &f2, cells), Some((12, 2)), "scale 2: physical cells, logical pointer");
    assert_eq!(cell_under(100.0, 45.0, 1, 0.0, 22, &f, cells), None, "no advance: no cell, no division by zero");
    assert_eq!(cell_under(100.0, 45.0, 1, 8.25, 0, &f, cells), None, "no row height: same");
}

#[test]
fn the_fitted_hit_test_follows_the_painted_frame_at_scale_3() {
    // Scale 3: 20 columns of 24.75 px (495 px) + 2 x 12 = 519 px of cells and frame, in a
    // 174-logical-px (522 px) surface: 3 px over, 1 more on the left than the raw frame says.
    let f = Frame { side: 12, top: 21, bottom: 18, stroke: 3, radius: 18 };
    let (cells, advance, row) = ((20, 4), 24.75_f32, 66);
    let size = (174, 130); // 390 px: 4 rows of 66 = 264 + 39 = 303, 87 px over
    let painted = f.fitted(cells, advance, row, (size.0 * 3, size.1 * 3));
    assert!(painted.side > f.side && painted.top > f.top, "the surface leaves room over: {painted:?}");
    // Half a physical pixel into the painted first cell: cell (0, 0).
    let (x, y) = ((f64::from(painted.side) + 0.5) / 3.0, (f64::from(painted.top) + 0.5) / 3.0);
    assert_eq!(cell_under_fitted(x, y, 3, advance, row, &f, cells, size), Some((0, 0)));
    // Half a pixel into the RAW frame's first cell: the painted margin, so no cell; the raw
    // `cell_under` would answer (0, 0), which is the drift this guards.
    let (x, y) = ((f64::from(f.side) + 0.5) / 3.0, (f64::from(f.top) + 0.5) / 3.0);
    assert_eq!(cell_under_fitted(x, y, 3, advance, row, &f, cells, size), None, "still in the painted margin");
    assert_eq!(cell_under(x, y, 3, advance, row, &f, cells), Some((0, 0)), "the raw frame disagrees");
}
