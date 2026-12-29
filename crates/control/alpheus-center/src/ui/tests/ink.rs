//! Tests of the shape helpers (`ink.rs`): each shape's chip, band, frame, tile and shadow, drawn
//! into a plain buffer.

use crate::look::shape::Shape;
use crate::ui::ink::{Ink, band, chip, darker, frame, tile_fill};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Borders;

const FILL: Color = Color::Rgb(10, 20, 30);
const BEHIND: Color = Color::Rgb(1, 2, 3);
const FG: Color = Color::Rgb(200, 210, 220);
const EDGE: Color = Color::Rgb(250, 0, 0);

fn buf() -> Buffer {
    let mut b = Buffer::empty(Rect::new(0, 0, 20, 4));
    for c in &mut b.content {
        c.set_bg(BEHIND);
    }
    b
}

fn ink() -> Ink {
    Ink { fg: FG, fill: FILL, behind: BEHIND, bold: false }
}

fn sym(b: &Buffer, x: u16, y: u16) -> String {
    b[(x, y)].symbol().to_string()
}

#[test]
fn chip_per_shape() {
    let all = Rect::new(0, 0, 20, 4);
    for shape in [Shape::Flat, Shape::Float] {
        let mut b = buf();
        assert_eq!(chip(&mut b, all, 2, 1, "abc", ink(), shape), 3);
        assert_eq!((sym(&b, 2, 1), b[(2, 1)].bg, b[(2, 1)].fg), ("a".into(), FILL, FG));
        assert_eq!(sym(&b, 5, 1), " ", "{shape:?}: nothing after the text");
    }
    let mut b = buf();
    assert_eq!(chip(&mut b, all, 2, 1, "abc", ink(), Shape::Round), 5);
    assert_eq!((sym(&b, 2, 1), b[(2, 1)].fg, b[(2, 1)].bg), ("\u{e0b6}".into(), FILL, BEHIND));
    assert_eq!((sym(&b, 3, 1), b[(3, 1)].bg), ("a".into(), FILL));
    assert_eq!((sym(&b, 6, 1), b[(6, 1)].fg, b[(6, 1)].bg), ("\u{e0b4}".into(), FILL, BEHIND));
    let mut b = buf();
    assert_eq!(chip(&mut b, all, 2, 1, "abc", ink(), Shape::Arrow), 4);
    assert_eq!((sym(&b, 2, 1), b[(2, 1)].bg), ("a".into(), FILL));
    assert_eq!((sym(&b, 5, 1), b[(5, 1)].fg, b[(5, 1)].bg), ("\u{e0b0}".into(), FILL, BEHIND));
    let mut b = buf();
    assert_eq!(chip(&mut b, all, 2, 1, "abc", ink(), Shape::Line), 3);
    let c = &b[(2, 1)];
    assert_eq!((c.symbol(), c.fg, c.bg), ("a", FILL, BEHIND));
    assert!(c.modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn chip_stays_inside_its_clip() {
    let clip = Rect::new(0, 0, 10, 4);
    let mut b = buf();
    chip(&mut b, clip, 8, 1, "abc", ink(), Shape::Round);
    for x in clip.right()..20 {
        assert_eq!(sym(&b, x, 1), " ", "cell {x} is outside the clip");
    }
}

#[test]
fn band_per_shape() {
    let r = Rect::new(2, 1, 8, 1);
    let mut b = buf();
    band(&mut b, r, FILL, EDGE, BEHIND, Shape::Flat);
    assert_eq!((sym(&b, 2, 1), b[(2, 1)].fg), ("▌".into(), EDGE));
    for x in 2..10 {
        assert_eq!(b[(x, 1)].bg, FILL);
    }
    let mut b = buf();
    band(&mut b, r, FILL, EDGE, BEHIND, Shape::Round);
    assert_eq!((sym(&b, 2, 1), sym(&b, 9, 1)), ("\u{e0b6}".into(), "\u{e0b4}".into()));
    assert_eq!(b[(5, 1)].bg, FILL);
    let mut b = buf();
    band(&mut b, r, FILL, EDGE, BEHIND, Shape::Arrow);
    assert_eq!((sym(&b, 9, 1), b[(9, 1)].bg), ("\u{e0b0}".into(), BEHIND));
    assert_eq!(b[(8, 1)].bg, FILL);
    let mut b = buf();
    band(&mut b, r, FILL, EDGE, BEHIND, Shape::Line);
    assert_eq!((sym(&b, 2, 1), b[(2, 1)].fg), ("▎".into(), EDGE));
    for x in 3..10 {
        assert_eq!(b[(x, 1)].bg, BEHIND);
        assert_eq!(sym(&b, x, 1), " ");
    }
}

#[test]
fn frame_table() {
    use ratatui::widgets::BorderType::*;
    let rows = [
        (Shape::Line, false, (Plain, Borders::TOP)),
        (Shape::Line, true, (Plain, Borders::TOP)),
        (Shape::Float, false, (Double, Borders::ALL)),
        (Shape::Float, true, (Double, Borders::ALL)),
        (Shape::Round, false, (Rounded, Borders::ALL)),
        (Shape::Flat, false, (Plain, Borders::ALL)),
        (Shape::Arrow, false, (Plain, Borders::ALL)),
        (Shape::Round, true, (Thick, Borders::ALL)),
        (Shape::Flat, true, (Thick, Borders::ALL)),
        (Shape::Arrow, true, (Thick, Borders::ALL)),
    ];
    for (shape, focused, want) in rows {
        assert_eq!(frame(shape, focused), want, "{shape:?} focused={focused}");
    }
}

#[test]
fn tile_fill_per_shape() {
    let r = Rect::new(2, 0, 6, 4);
    let mut b = buf();
    assert_eq!(tile_fill(&mut b, r, FILL, BEHIND, Shape::Round), FILL);
    assert_eq!([sym(&b, 2, 0), sym(&b, 7, 0), sym(&b, 2, 3), sym(&b, 7, 3)], ["▗", "▖", "▝", "▘"].map(String::from));
    assert_eq!(b[(4, 1)].bg, FILL);
    assert_eq!(b[(4, 2)].bg, FILL);
    // Two rows: square.
    let mut b = buf();
    let flat = Rect::new(2, 0, 6, 2);
    assert_eq!(tile_fill(&mut b, flat, FILL, BEHIND, Shape::Round), FILL);
    assert_eq!((sym(&b, 2, 0), b[(2, 0)].bg, b[(7, 1)].bg), (" ".into(), FILL, FILL));
    // Float.
    let mut b = buf();
    assert_eq!(tile_fill(&mut b, r, FILL, BEHIND, Shape::Float), FILL);
    assert_eq!((sym(&b, 7, 1), b[(7, 1)].fg), ("█".into(), darker(BEHIND)));
    assert_eq!((sym(&b, 4, 3), b[(4, 3)].fg), ("▀".into(), darker(BEHIND)));
    assert_eq!(b[(6, 2)].bg, FILL, "the body ends one cell short");
    assert_eq!(b[(7, 0)].bg, BEHIND);
    // Line.
    let mut b = buf();
    assert_eq!(tile_fill(&mut b, r, FILL, BEHIND, Shape::Line), BEHIND);
    for y in 0..4 {
        assert_eq!((sym(&b, 2, y), b[(2, y)].fg), ("▎".into(), FILL));
    }
    assert_eq!(b[(4, 1)].bg, BEHIND);
    // Flat and Arrow: plain fill.
    let mut b = buf();
    assert_eq!(tile_fill(&mut b, r, FILL, BEHIND, Shape::Flat), FILL);
    assert_eq!(b[(2, 0)].bg, FILL);
}

#[test]
fn empty_rects_draw_nothing_and_never_underflow() {
    let shapes = [Shape::Flat, Shape::Round, Shape::Arrow, Shape::Line, Shape::Float];
    for r in [Rect::new(0, 0, 0, 3), Rect::new(0, 0, 5, 0), Rect::new(0, 0, 0, 0)] {
        for shape in shapes {
            let mut b = buf();
            let before = b.clone();
            band(&mut b, r, FILL, EDGE, BEHIND, shape);
            assert_eq!(b, before, "band {shape:?} on {r:?}");
            let on = tile_fill(&mut b, r, FILL, BEHIND, shape);
            assert_eq!(b, before, "tile_fill {shape:?} on {r:?}");
            assert_eq!(on, if shape == Shape::Line { BEHIND } else { FILL }, "{shape:?}: the content colour is still reported");
        }
    }
}

#[test]
fn darker_moves_45_percent_to_black() {
    assert_eq!(darker(Color::Rgb(200, 100, 0)), Color::Rgb(110, 55, 0));
    assert_eq!(darker(Color::Reset), Color::Reset);
}
