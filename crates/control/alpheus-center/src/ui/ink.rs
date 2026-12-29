//! The theme's shape (the bar's `style`) applied to the control center's controls.
//!
//! One `chip` draws a filled label the way the shape cuts it: square, round caps, an arrow tip, or
//! coloured underlined text. `band`, `frame` and `tile_fill` do the same for rows, cards and
//! tiles. `Shape::of` (`look/shape.rs`) maps the styles: islands is `Shape::Round`, powerline `Shape::Arrow`, underline
//! `Shape::Line` and the band styles (floating, ghost, ...) `Shape::Float`; flat is `Shape::Flat`. The round and
//! arrow caps are Nerd Font glyphs.
//!
//! Never:
//! - write outside its clip: every write goes through `draw::put` or `draw::clear`;
//! - read the `App` or the theme: the colours and the shape come in as arguments.
//!
//! See: docs/features/control-center.md, docs/features/themes.md.

use super::draw::{clear, put};
use crate::look::shape::Shape;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{BorderType, Borders};

/// The colours of a chip: `fg` text on `fill`, over `behind`.
#[derive(Debug, Clone, Copy)]
pub struct Ink {
    pub fg: Color,
    pub fill: Color,
    pub behind: Color,
    pub bold: bool,
}

/// A filled label, cut by the shape. Returns the width drawn.
pub fn chip(buf: &mut Buffer, clip: Rect, x: u16, y: u16, text: &str, ink: Ink, shape: Shape) -> u16 {
    let m = if ink.bold { Modifier::BOLD } else { Modifier::empty() };
    let body = Style::default().fg(ink.fg).bg(ink.fill).add_modifier(m);
    let cap = Style::default().fg(ink.fill).bg(ink.behind);
    match shape {
        Shape::Flat | Shape::Float => put(buf, clip, x, y, text, body),
        Shape::Round => {
            let mut w = put(buf, clip, x, y, "\u{e0b6}", cap);
            w += put(buf, clip, x + w, y, text, body);
            w + put(buf, clip, x + w, y, "\u{e0b4}", cap)
        }
        Shape::Arrow => {
            let w = put(buf, clip, x, y, text, body);
            w + put(buf, clip, x + w, y, "\u{e0b0}", cap)
        }
        // No fill: the fill colour becomes the ink, underlined.
        Shape::Line => put(buf, clip, x, y, text, Style::default().fg(ink.fill).bg(ink.behind).add_modifier(m | Modifier::UNDERLINED)),
    }
}

/// A full-width band (a focused row, an active rail entry), cut by the shape.
pub fn band(buf: &mut Buffer, r: Rect, fill: Color, edge: Color, behind: Color, shape: Shape) {
    if r.is_empty() {
        return;
    }
    let y = r.y;
    match shape {
        Shape::Flat | Shape::Float => {
            clear(buf, r, Style::default().bg(fill));
            put(buf, r, r.x, y, "▌", Style::default().fg(edge).bg(fill));
        }
        Shape::Round => {
            clear(buf, r, Style::default().bg(fill));
            put(buf, r, r.x, y, "\u{e0b6}", Style::default().fg(fill).bg(behind));
            put(buf, r, r.right() - 1, y, "\u{e0b4}", Style::default().fg(fill).bg(behind));
        }
        Shape::Arrow => {
            let inner = Rect::new(r.x, y, r.width.saturating_sub(1), 1);
            clear(buf, inner, Style::default().bg(fill));
            put(buf, r, r.x, y, "▌", Style::default().fg(edge).bg(fill));
            put(buf, r, r.right() - 1, y, "\u{e0b0}", Style::default().fg(fill).bg(behind));
        }
        // No band: a bar on the left only; the label underlines itself.
        Shape::Line => {
            put(buf, r, r.x, y, "▎", Style::default().fg(edge).bg(behind));
        }
    }
}

/// The frame a card takes: border type and sides.
pub fn frame(shape: Shape, focused: bool) -> (BorderType, Borders) {
    match (shape, focused) {
        (Shape::Line, _) => (BorderType::Plain, Borders::TOP),
        (Shape::Float, _) => (BorderType::Double, Borders::ALL),
        (Shape::Round, false) => (BorderType::Rounded, Borders::ALL),
        (Shape::Arrow | Shape::Flat, false) => (BorderType::Plain, Borders::ALL),
        (_, true) => (BorderType::Thick, Borders::ALL),
    }
}

/// A filled tile, cut by the shape: quadrant corners when round, a drop
/// shadow when floating, a left bar and no fill under the line style.
/// Returns the colour the tile's content sits on.
pub fn tile_fill(buf: &mut Buffer, r: Rect, fill: Color, behind: Color, shape: Shape) -> Color {
    if r.is_empty() {
        return if shape == Shape::Line { behind } else { fill };
    }
    match shape {
        Shape::Line => {
            clear(buf, r, Style::default().bg(behind));
            for y in r.top()..r.bottom() {
                put(buf, r, r.x, y, "▎", Style::default().fg(fill).bg(behind));
            }
            behind
        }
        Shape::Round if r.height >= 3 => {
            clear(buf, r, Style::default().bg(fill));
            let top = Rect::new(r.x, r.y, r.width, 1);
            let bot = Rect::new(r.x, r.bottom() - 1, r.width, 1);
            let edge = Style::default().fg(fill).bg(behind);
            clear(buf, top, edge);
            clear(buf, bot, edge);
            for x in r.left()..r.right() {
                let (t, b) = if x == r.left() {
                    ("▗", "▝")
                } else if x == r.right() - 1 {
                    ("▖", "▘")
                } else {
                    ("▄", "▀")
                };
                put(buf, r, x, r.y, t, edge);
                put(buf, r, x, r.bottom() - 1, b, edge);
            }
            fill
        }
        Shape::Float => {
            let body = Rect::new(r.x, r.y, r.width.saturating_sub(1), r.height.saturating_sub(1));
            clear(buf, r, Style::default().bg(behind));
            clear(buf, body, Style::default().bg(fill));
            let shadow = Style::default().fg(darker(behind)).bg(behind);
            for y in (r.y + 1)..r.bottom() {
                put(buf, r, r.right() - 1, y, "█", shadow);
            }
            for x in (r.x + 1)..r.right() {
                put(buf, r, x, r.bottom() - 1, "▀", shadow);
            }
            fill
        }
        _ => {
            clear(buf, r, Style::default().bg(fill));
            fill
        }
    }
}

/// `c` moved 45 % toward black: a shadow under anything on `c`.
pub fn darker(c: Color) -> Color {
    match c {
        Color::Rgb(r, g, b) => {
            let k = |v: u8| (u16::from(v) * 55 / 100) as u8;
            Color::Rgb(k(r), k(g), k(b))
        }
        other => other,
    }
}
