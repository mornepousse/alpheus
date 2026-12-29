//! What the painter's pixel tests share: the fonts of the test fixtures, a palette of distinct roles, a painted
//! box to read pixels from, and the layout tests' bar with its buffer.

use super::super::*;
use crate::layout::grid::style::Style;
use alpheus_common::theme::hues::Hues;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

pub(super) fn fonts() -> Fonts {
    let (p, w) = Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT)
        .expect("no monospace font available: run the tests inside `nix develop` (ALPHEUS_POLICES)");
    assert_eq!(w, None, "JetBrainsMono Nerd Font Mono expected (nix develop)");
    p
}

/// 16 different colours, one per role: a tint resolved to the wrong role shows.
pub(super) fn distinct() -> Roles {
    let c = |i: u8| Rgb(i * 15, 255 - i * 15, i * 7);
    Roles {
        bar_bg: c(1),
        pill_bg: c(2),
        popup_bg: c(3),
        raised: c(4),
        selection: c(5),
        fg: c(6),
        fg_dim: c(7),
        on_accent: c(8),
        accent: c(9),
        accent_container: c(10),
        accent2: c(11),
        accent2_container: c(12),
        ok: c(13),
        warn: c(14),
        error: c(15),
        urgent: c(16),
        hues: Hues {
            red: Rgb(17, 100 + 17, 200),
            orange: Rgb(18, 100 + 18, 200),
            yellow: Rgb(19, 100 + 19, 200),
            green: Rgb(20, 100 + 20, 200),
            cyan: Rgb(21, 100 + 21, 200),
            blue: Rgb(22, 100 + 22, 200),
            purple: Rgb(23, 100 + 23, 200),
        },
    }
}

/// The pixel tests' surface: `rows` painted in a box of the cells' size plus the frame, the rows
/// `DEFAULT_HEIGHT * scale` tall.
pub(super) struct Surface {
    pub(super) px: Vec<u8>,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) rh: u32,
    pub(super) frame: Frame,
    pub(super) advance: f32,
}

impl Surface {
    pub(super) fn paint(p: &mut Fonts, b: &Boxed, scale: i32) -> Surface {
        let pal = Roles::default();
        let (advance, frame) = (p.advance(scale), p.frame(scale));
        let (cols, rows) = b.cells();
        let rh = DEFAULT_HEIGHT * scale as u32;
        let (w, h) = ((f32::from(cols) * advance).ceil() as u32 + frame.extra().0, u32::from(rows) * rh + frame.extra().1);
        let mut px = vec![0x11u8; (w * h * 4) as usize];
        p.paint_boxed(b, &pal, &mut px, w, h, rh, scale, FrameInk::Border);
        Surface { px, w, h, rh, frame, advance }
    }

    /// (r, g, b, a)
    pub(super) fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let o = ((y * self.w + x) * 4) as usize;
        [self.px[o + 2], self.px[o + 1], self.px[o], self.px[o + 3]]
    }

    pub(super) fn opaque(rgb: Rgb) -> [u8; 4] {
        [rgb.0, rgb.1, rgb.2, 255]
    }
}

pub(super) fn text_row(columns: u16, text: &str) -> Grid {
    let mut g = Grid::empty(columns);
    g.write(0, columns, text, Style::NORMAL);
    g
}

/// The layout tests' bar (launcher, workspaces, title, clock), hues on.
pub(super) fn fixture_bar() -> crate::state::bar::Bar {
    use crate::state::{bar::Bar, msg::Msg};
    let mut b = Bar::new(alpheus_config::bar::bar_config::BarConfig::default());
    b.apply(Msg::Compositor(Some(alpheus_compositor::state::example::example())));
    b.apply(Msg::Clock(alpheus_base::sys::clock::LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 }));
    b.module_colors = ModuleColors::Full;
    b
}

/// A bar `columns` wide at `scale`: its physical size and a buffer full of `junk`.
pub(super) fn bar_buffer(p: &mut Fonts, columns: u16, scale: i32, junk: u8) -> (u32, u32, Vec<u8>) {
    let av = p.advance(scale);
    let (w, h) = ((av * f32::from(columns)).ceil() as u32, DEFAULT_HEIGHT * scale as u32);
    (w, h, vec![junk; (w * h * 4) as usize])
}
