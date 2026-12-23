//! Pixel tests of the resources popup's graphs (`plot`) and of `mix` and `pixel`.

use super::super::*;
use super::support::*;
use crate::widgets::boxed::Series;

const BG: Rgb = Rgb(10, 20, 30);

fn px(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![0u8; (w * h * 4) as usize];
    rect(&mut v, w, h, (0, w), (0, h), BG);
    v
}

fn get(v: &[u8], w: u32, x: u32, y: u32) -> Rgb {
    let o = ((y * w + x) * 4) as usize;
    Rgb(v[o + 2], v[o + 1], v[o])
}

fn graph(points: Vec<Option<u16>>, ink: Tint, fill: bool) -> Graph {
    Graph { row: 0, col: 0, width: 0, rows: 0, series: vec![Series { points, ink, fill }] }
}

/// Body rows of a column: the first row (from the top of the area) holding something else than `BG`
/// and the baseline, or None.
fn top_of(v: &[u8], w: u32, x: u32, y0: u32, bottom: u32) -> Option<u32> {
    (y0..bottom).find(|&y| get(v, w, x, y) != BG)
}

#[test]
fn mix_is_rounded_per_channel() {
    assert_eq!(mix(Rgb(255, 0, 100), Rgb(0, 0, 0), 40), Rgb(102, 0, 40));
    assert_eq!(mix(Rgb(255, 0, 100), Rgb(0, 0, 0), 0), Rgb(0, 0, 0));
    assert_eq!(mix(Rgb(1, 0, 0), Rgb(0, 0, 0), 50), Rgb(1, 0, 0), "half rounds up");
    assert_eq!(mix(Rgb(0, 0, 0), Rgb(1, 1, 1), 40), Rgb(1, 1, 1), "0.6 rounds up");
    assert_eq!(mix(Rgb(255, 0, 100), Rgb(1, 1, 1), 100), Rgb(255, 0, 100));
}

/// A pixel past the right edge of its row is no pixel, not the next row's first one.
#[test]
fn a_pixel_past_the_row_s_end_is_none() {
    // 2 x 2, BGRA: row 0 is (1, 2), row 1 is (3, 4) in the red channel.
    let px = [0, 0, 1, 255, 0, 0, 2, 255, 0, 0, 3, 255, 0, 0, 4, 255];
    assert_eq!(pixel(&px, 2, 1, 0), Some(Rgb(2, 0, 0)));
    assert_eq!(pixel(&px, 2, 0, 1), Some(Rgb(3, 0, 0)));
    assert_eq!(pixel(&px, 2, 2, 0), None, "x = width is off the row");
    assert_eq!(pixel(&px, 2, 0, 2), None, "y = height is off the buffer");
}

/// 60 points over fewer than 60 px: some blocks are empty, the others tile the width exactly.
#[test]
fn plot_tiles_columns_exactly_at_every_scale() {
    let roles = distinct();
    let ink = color(&roles, BG, Tint::Hue(Hue::Cyan));
    for scale in 1..=3u32 {
        let (w, h) = (80 * scale, 40 * scale);
        let (x0, x1, y0, y1) = (10 * scale, 10 * scale + 37 * scale, 4 * scale, 4 * scale + 20 * scale + scale);
        let g = graph(vec![Some(1000); 60], Tint::Hue(Hue::Cyan), true);
        let mut v = px(w, h);
        plot(&mut v, w, h, (x0, y0, x1, y1), &g, &roles, BG, scale, scale as i32);
        let bottom = y1 - scale;
        for x in 0..w {
            let inside = (x0..x1).contains(&x);
            assert_eq!(get(&v, w, x, y0) == ink, inside, "scale {scale}, column {x}: ink at the area's top row");
            for y in y0 + scale..bottom {
                assert_eq!(get(&v, w, x, y) != BG, inside, "scale {scale}, column {x}, row {y}: body");
            }
        }
    }
}

#[test]
fn plot_heights_and_gaps() {
    let roles = distinct();
    let (w, h, stroke) = (40, 30, 1);
    let (y0, y1) = (2, 2 + 20 + stroke); // H = 20, bottom = 22
    let bottom = y1 - stroke;
    let g = graph(vec![None, Some(0), Some(500), Some(1000)], Tint::Hue(Hue::Cyan), true);
    let mut v = px(w, h);
    plot(&mut v, w, h, (0, y0, 40, y1), &g, &roles, BG, stroke, 1);
    let line = roles.border_over(BG);
    for x in [0, 5, 9, 10, 15, 19] {
        assert_eq!(top_of(&v, w, x, y0, bottom), None, "block 0 or 1 at {x}: only the baseline");
    }
    for x in 0..40 {
        assert_eq!(get(&v, w, x, bottom), line, "the baseline under every column");
    }
    assert_eq!(top_of(&v, w, 20, y0, bottom), Some(bottom - 10));
    assert_eq!(top_of(&v, w, 29, y0, bottom), Some(bottom - 10));
    assert_eq!(top_of(&v, w, 30, y0, bottom), Some(y0));
    assert_eq!(top_of(&v, w, 39, y0, bottom), Some(y0));
    // The minimum stroke: a tiny value is `scale` px tall, at any scale.
    for scale in 1..=3u32 {
        let g = graph(vec![Some(1)], Tint::Hue(Hue::Cyan), true);
        let mut v = px(w, h);
        plot(&mut v, w, h, (0, 0, 10, 20 + scale), &g, &roles, BG, scale, scale as i32);
        let bottom = 20;
        assert_eq!(top_of(&v, w, 3, 0, bottom), Some(bottom - scale), "scale {scale}");
    }
}

#[test]
fn plot_writes_only_exact_colours() {
    let roles = distinct();
    let (w, h, stroke) = (47, 30, 2);
    let g = Graph {
        row: 0,
        col: 0,
        width: 0,
        rows: 0,
        series: vec![
            Series { points: (0..60).map(|i| Some(i * 16)).collect(), ink: Tint::Hue(Hue::Cyan), fill: true },
            Series { points: (0..60).map(|i| (i % 7 != 0).then_some(1000 - i * 10)).collect(), ink: Tint::FgDim, fill: false },
        ],
    };
    let mut v = px(w, h);
    plot(&mut v, w, h, (3, 2, 44, 28), &g, &roles, BG, stroke, 1);
    let cyan = color(&roles, BG, Tint::Hue(Hue::Cyan));
    let allowed = [BG, roles.border_over(BG), mix(cyan, BG, BODY_ALPHA), cyan, roles.fg_dim];
    for y in 0..h {
        for x in 0..w {
            let c = get(&v, w, x, y);
            assert!(allowed.contains(&c), "({x}, {y}) is {c:?}");
        }
    }
}

#[test]
fn plot_lines_draw_only_their_top_and_win_over_the_fills() {
    let roles = distinct();
    let cyan = color(&roles, BG, Tint::Hue(Hue::Cyan));
    // A line series alone: its top row, no body under it.
    let (w, h) = (40, 30);
    let g = graph(vec![Some(500); 10], Tint::Hue(Hue::Cyan), false);
    let mut v = px(w, h);
    plot(&mut v, w, h, (0, 0, 40, 21), &g, &roles, BG, 1, 1);
    assert_eq!(get(&v, w, 5, 10), cyan, "the line at bottom (20) - 10");
    for y in (0..10).chain(11..20) {
        assert_eq!(get(&v, w, 5, y), BG, "row {y}");
    }
    // Over a filled series: the line wins, whatever the order written.
    let (w, h) = (20, 30);
    let g = Graph {
        row: 0,
        col: 0,
        width: 0,
        rows: 0,
        series: vec![
            Series { points: vec![Some(500); 4], ink: Tint::FgDim, fill: false },
            Series { points: vec![Some(1000); 4], ink: Tint::Hue(Hue::Cyan), fill: true },
        ],
    };
    let mut v = px(w, h);
    plot(&mut v, w, h, (0, 0, 20, 21), &g, &roles, BG, 1, 1);
    assert_eq!(get(&v, w, 5, 10), roles.fg_dim, "the line wins over the body, whatever the order written");
}

#[test]
fn plot_clips_to_the_buffer() {
    let roles = distinct();
    let (w, h) = (20, 12);
    let g = graph(vec![Some(1000); 7], Tint::Hue(Hue::Cyan), true);
    let mut v = px(w, h);
    let len = v.len();
    plot(&mut v, w, h, (10, 4, 50, 40), &g, &roles, BG, 1, 1);
    assert_eq!(v.len(), len);
    assert_ne!(get(&v, w, 19, 4), BG, "the visible part is drawn");
    assert_eq!(get(&v, w, 9, 6), BG, "left of the area: untouched");
    let mut v = px(w, h);
    plot(&mut v, w, h, (30, 20, 60, 50), &g, &roles, BG, 1, 1);
    assert_eq!(v, px(w, h), "wholly outside: nothing written");
    plot(&mut v, w, h, (5, 5, 5, 9), &g, &roles, BG, 1, 1);
    plot(&mut v, w, h, (5, 9, 9, 5), &g, &roles, BG, 1, 1);
    plot(&mut v, w, h, (0, 0, 10, 1), &g, &roles, BG, 3, 1);
}

#[test]
fn paint_boxed_draws_a_graph_where_its_cells_are() {
    let mut p = fonts();
    let roles = Roles::default(); // what `Surface::paint` uses
    let mut b = Boxed { rows: (0..6).map(|_| text_row(12, "")).collect(), ..Boxed::default() };
    b.graphs.push(Graph {
        row: 2,
        col: 2,
        width: 8,
        rows: 2,
        series: vec![Series { points: vec![Some(1000); 8], ink: Tint::Hue(Hue::Cyan), fill: false }],
    });
    let scale = 1;
    let s = Surface::paint(&mut p, &b, scale);
    let cyan = Surface::opaque(roles.hues.cyan);
    let (f, rh) = (&s.frame, s.rh);
    let inset = 2 * scale as u32;
    let (x0, x1) = (f.side + p.edge(2), f.side + p.edge(10));
    let (y0, y1) = (f.top + 2 * rh + inset, f.top + 4 * rh - inset);
    let mut seen = 0;
    for y in 0..s.h {
        for x in 0..s.w {
            if s.at(x, y) == cyan {
                seen += 1;
                assert!((x0..x1).contains(&x) && (y0..y1).contains(&y), "cyan at ({x}, {y}) outside {x0}..{x1} x {y0}..{y1}");
            }
        }
    }
    assert!(seen >= (x1 - x0) as usize - 8, "the line is drawn: {seen}");
    assert_eq!(
        (s.at(x0 + 1, y0), s.at(x0 + 1, y0 - 1)),
        (cyan, Surface::opaque(Roles::default().popup_bg)),
        "the line sits on the area's first row"
    );
}
