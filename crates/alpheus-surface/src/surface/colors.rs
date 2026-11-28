//! Colours and modifiers, from ratatui to RGB: what a cell of the buffer `ui` draws looks like
//! once the terminal's palette is the theme's.
//!
//! A terminal resolves `Reset` and the sixteen named colours through its own palette; the surface
//! has none, so they map to the theme's roles. Reversed and dim are resolved here, so the painter
//! only ever sees a foreground, a background, bold and underline.

use alpheus_center::theme::Theme;
use alpheus_common::theme::{Rgb, Roles};
use alpheus_paint::cells::CellStyle;
use alpheus_paint::pixels::mix;
use ratatui::buffer::Cell;
use ratatui::style::{Color, Modifier};

/// Which side of a cell a colour is for: `Reset` is the theme's text on one, its screen on the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Fg,
    Bg,
}

/// The theme's `pick`ed role as RGB; a role that is not an RGB colour takes the default theme's.
fn role(theme: &Theme, pick: fn(&Theme) -> Color) -> Rgb {
    match pick(theme) {
        Color::Rgb(r, g, b) => Rgb(r, g, b),
        _ => match pick(&Theme::default()) {
            Color::Rgb(r, g, b) => Rgb(r, g, b),
            _ => Rgb(0, 0, 0),
        },
    }
}

/// The colour of the box's frame: the theme's `fg_dim` at 40 % over its screen, as every boxed
/// surface of the bar draws it (`Roles::border_over`; a `Theme` keeps the two roles it needs).
pub fn border(theme: &Theme) -> Rgb {
    let roles = Roles { fg_dim: role(theme, |t| t.muted), ..Roles::default() };
    roles.border_over(role(theme, |t| t.bg))
}

/// `c` as RGB on `side`, the named and indexed colours through the theme's roles.
pub fn rgb(c: Color, side: Side, theme: &Theme) -> Rgb {
    match c {
        Color::Reset => match side {
            Side::Fg => role(theme, |t| t.fg),
            Side::Bg => role(theme, |t| t.bg),
        },
        Color::Rgb(r, g, b) => Rgb(r, g, b),
        Color::Indexed(n) => indexed(n, side, theme),
        Color::Black => role(theme, |t| t.bg),
        Color::Red | Color::LightRed => role(theme, |t| t.red),
        Color::Green | Color::LightGreen => role(theme, |t| t.green),
        Color::Yellow | Color::LightYellow => role(theme, |t| t.yellow),
        Color::Blue | Color::LightBlue => role(theme, |t| t.blue),
        Color::Magenta | Color::LightMagenta => role(theme, |t| t.purple),
        Color::Cyan | Color::LightCyan => role(theme, |t| t.cyan),
        Color::Gray | Color::White => role(theme, |t| t.fg),
        Color::DarkGray => role(theme, |t| t.muted),
    }
}

/// An xterm 256-colour index: 0..=15 the named colours in ANSI order, then the 6×6×6 cube and the
/// grey ramp, which are fixed colours.
fn indexed(n: u8, side: Side, theme: &Theme) -> Rgb {
    const NAMED: [Color; 16] = [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
    ];
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match n {
        0..=15 => rgb(NAMED[usize::from(n)], side, theme),
        16..=231 => {
            let i = usize::from(n - 16);
            Rgb(LEVELS[i / 36], LEVELS[i / 6 % 6], LEVELS[i % 6])
        }
        232..=255 => {
            let grey = 8 + 10 * (n - 232);
            Rgb(grey, grey, grey)
        }
    }
}

/// A buffer cell's colours with its modifiers resolved: reversed swaps them, then dim mixes the
/// foreground halfway to the background. Bold and underline are carried to the painter.
pub fn cell_style(cell: &Cell, theme: &Theme) -> CellStyle {
    let (mut fg, mut bg) = (rgb(cell.fg, Side::Fg, theme), rgb(cell.bg, Side::Bg, theme));
    let m = cell.modifier;
    if m.contains(Modifier::REVERSED) {
        (fg, bg) = (bg, fg);
    }
    if m.contains(Modifier::DIM) {
        fg = mix(fg, bg, 50);
    }
    CellStyle { fg, bg, bold: m.contains(Modifier::BOLD), underline: m.contains(Modifier::UNDERLINED) }
}

#[cfg(test)]
mod tests;
