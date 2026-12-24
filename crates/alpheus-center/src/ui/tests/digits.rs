//! Tests of the block digits (`digits.rs`): the glyphs drawn and their clip.

use crate::ui::digits::{big_glyph, bitmap};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

fn rows(buf: &Buffer, w: u16) -> Vec<String> {
    (0..3).map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect()).collect()
}

#[test]
fn big_digits() {
    let area = Rect::new(0, 0, 8, 3);
    let mut buf = Buffer::empty(area);
    assert_eq!(big_glyph(&mut buf, area, 0, 0, '1', 1, Style::default()), 3);
    assert_eq!(rows(&buf, 3), ["▄█ ", " █ ", "▀▀▀"]);
    let mut buf = Buffer::empty(area);
    assert_eq!(big_glyph(&mut buf, area, 0, 0, ':', 1, Style::default()), 1);
    assert_eq!(rows(&buf, 1), ["▄", "▄", " "]);
    let mut buf = Buffer::empty(area);
    assert_eq!(big_glyph(&mut buf, area, 0, 0, '1', 2, Style::default()), 6);
    assert_eq!(rows(&buf, 6), ["▄▄██  ", "  ██  ", "▀▀▀▀▀▀"]);
    let mut buf = Buffer::empty(area);
    assert_eq!(big_glyph(&mut buf, area, 0, 0, ':', 2, Style::default()), 2);
    assert_eq!(rows(&buf, 2), ["▄▄", "▄▄", "  "]);
}

#[test]
fn every_digit_has_a_bitmap_and_stays_in_its_clip() {
    for ch in "0123456789:".chars() {
        assert_ne!(bitmap(ch), [0; 5], "{ch}");
    }
    assert_eq!(bitmap('x'), [0; 5]);
    let mut buf = Buffer::empty(Rect::new(0, 0, 8, 3));
    let clip = Rect::new(0, 0, 2, 3);
    big_glyph(&mut buf, clip, 0, 0, '8', 1, Style::default());
    assert_eq!(buf[(2, 0)].symbol(), " ", "nothing past the clip");
}
