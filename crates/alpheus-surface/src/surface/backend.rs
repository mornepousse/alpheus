//! The ratatui backend of the surface and the painting of its buffer.
//!
//! `SurfaceBackend` keeps the cells ratatui draws and notes whether a draw changed any, so a turn
//! that changed nothing paints nothing. `paint` turns the buffer into pixels, a full repaint of
//! the box: the damage strategy is "everything when ratatui's own diff found a change, a configure
//! or a scale change, nothing otherwise".

use super::colors::{Side, cell_style, rgb};
use super::geometry::BoxGeometry;
use alpheus_center::theme::Theme;
use alpheus_common::theme::Rgb;
use alpheus_paint::cells::CellGeometry;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::frame::draw_frame;
use alpheus_paint::pixels::rect;
use ratatui::backend::{Backend, ClearType, WindowSize};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Position, Rect, Size};
use ratatui::style::Color;
use ratatui::text::Span;
use std::convert::Infallible;

/// A backend that draws into a buffer of its own and says whether anything in it changed.
pub struct SurfaceBackend {
    buffer: Buffer,
    changed: bool,
    cursor: Position,
}

impl SurfaceBackend {
    pub fn new(cells: (u16, u16)) -> Self {
        SurfaceBackend { buffer: Buffer::empty(Rect::new(0, 0, cells.0, cells.1)), changed: true, cursor: Position::ORIGIN }
    }

    /// A new size in cells. `Terminal` follows by itself (it sees `size` change on its next draw
    /// and clears), which marks the buffer changed.
    pub fn resize(&mut self, cells: (u16, u16)) {
        self.buffer.resize(Rect::new(0, 0, cells.0, cells.1));
        self.changed = true;
    }

    /// Whether the buffer changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }
}

impl Backend for SurfaceBackend {
    type Error = Infallible;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        for (x, y, cell) in content {
            if let Some(dst) = self.buffer.cell_mut((x, y)) {
                dst.clone_from(cell);
                self.changed = true;
            }
        }
        Ok(())
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }

    fn get_cursor_position(&mut self) -> Result<Position, Self::Error> {
        Ok(self.cursor)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Self::Error> {
        self.cursor = position.into();
        Ok(())
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.buffer.reset();
        self.changed = true;
        Ok(())
    }

    /// A full-screen viewport only ever clears everything; a part is not needed.
    fn clear_region(&mut self, clear_type: ClearType) -> Result<(), Self::Error> {
        match clear_type {
            ClearType::All => self.clear(),
            _ => Ok(()),
        }
    }

    fn size(&self) -> Result<Size, Self::Error> {
        Ok(self.buffer.area.as_size())
    }

    /// The cells; the pixels are 0 × 0 ("not known", as a terminal that does not report them).
    fn window_size(&mut self) -> Result<WindowSize, Self::Error> {
        Ok(WindowSize { columns_rows: self.buffer.area.as_size(), pixels: Size::new(0, 0) })
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// `buf` painted into `px` (premultiplied ARGB8888, `g.size` logical px at `g.scale`): the whole
/// surface in `theme.bg`, every cell, then the frame's stroke and rounded corners in `border`.
/// A wide symbol (two columns) is one cell of two and the cell after it is not painted: ratatui
/// leaves whatever was there before in it.
pub fn paint(fonts: &mut Fonts, buf: &Buffer, theme: &Theme, border: Rgb, g: &BoxGeometry, px: &mut [u8]) {
    let e = g.scale.max(1) as u32;
    let size = (g.size.0 * e, g.size.1 * e);
    let frame = g.painted_frame();
    let bg = rgb(Color::Reset, Side::Bg, theme);
    rect(px, size.0, size.1, (0, size.0), (0, size.1), bg);
    fonts.set_scale(g.scale);
    let geometry = CellGeometry { origin: (frame.side, frame.top), advance: g.advance, row_height: g.row_height };
    let area = buf.area;
    for row in 0..area.height {
        let mut col = 0;
        while col < area.width {
            let cell = &buf[(area.x + col, area.y + row)];
            let symbol = cell.symbol();
            let wide = col + 1 < area.width && Span::raw(symbol).width() >= 2;
            let ch = symbol.chars().next().unwrap_or(' ');
            fonts.paint_cell(px, size, &geometry, col, row, if wide { 2 } else { 1 }, ch, cell_style(cell, theme));
            col += if wide { 2 } else { 1 };
        }
    }
    draw_frame(px, size.0, size.1, &frame, border);
}

#[cfg(test)]
mod tests;
