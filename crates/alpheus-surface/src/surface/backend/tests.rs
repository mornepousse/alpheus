use super::*;
use crate::surface::geometry::{CELLS, geometry};
use alpheus_center::app::App;
use alpheus_center::app::keymap::Keymap;
use alpheus_center::config::Config;
use alpheus_center::ui;
use alpheus_common::config::font::FontConfig;
use alpheus_paint::pixels::{cell_edge, pixel};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Style;
use std::time::Instant;

const ROW: u32 = 22;
const BLUE: Rgb = Rgb(10, 20, 200);
const BORDER: Rgb = Rgb(240, 10, 10);

fn fonts() -> Fonts {
    let (p, w) = Fonts::load(&FontConfig::default(), ROW)
        .expect("no monospace font available: run the tests inside `nix develop` (ALPHEUS_POLICES)");
    assert_eq!(w, None, "JetBrainsMono Nerd Font Mono expected (nix develop)");
    p
}

fn app() -> App {
    App::new(Config::default(), Theme::default(), Keymap::default(), Instant::now())
}

#[test]
fn a_drawn_frame_reports_a_change_and_an_identical_one_does_not() {
    let app = app();
    let mut t = Terminal::new(SurfaceBackend::new(CELLS)).unwrap();
    t.backend_mut().take_changed();
    t.draw(|f| {
        ui::render_at(f, &app, None);
    })
    .unwrap();
    assert!(t.backend_mut().take_changed(), "the first frame changes the blank buffer");
    t.draw(|f| {
        ui::render_at(f, &app, None);
    })
    .unwrap();
    assert!(!t.backend_mut().take_changed(), "the same frame again: nothing to paint");
}

#[test]
fn a_new_size_is_a_change() {
    let mut b = SurfaceBackend::new((10, 3));
    b.take_changed();
    b.resize((12, 4));
    assert_eq!(b.size().unwrap(), Size::new(12, 4));
    assert!(b.take_changed());
    assert!(!b.take_changed(), "taken once");
}

#[test]
fn the_backend_buffer_matches_the_test_backend() {
    let app = app();
    let mut surface = Terminal::new(SurfaceBackend::new(CELLS)).unwrap();
    let mut test = Terminal::new(TestBackend::new(CELLS.0, CELLS.1)).unwrap();
    for _ in 0..2 {
        surface
            .draw(|f| {
                ui::render_at(f, &app, None);
            })
            .unwrap();
        test.draw(|f| {
            ui::render_at(f, &app, None);
        })
        .unwrap();
    }
    assert_eq!(surface.backend().buffer(), test.backend().buffer());
    assert!(surface.backend().buffer().content.iter().any(|c| c.symbol() != " "), "something was drawn");
}

/// A 10 × 3 buffer, every cell a space on the theme's background, with `put` applied.
fn buffer(put: impl FnOnce(&mut Buffer)) -> Buffer {
    let mut b = Buffer::empty(Rect::new(0, 0, 10, 3));
    put(&mut b);
    b
}

/// A box of 10 × 3 cells at `scale` and a canvas of the surface's size (filled with a marker
/// the painter overwrites), with one row of canvas more than the surface to see overruns.
fn canvas(f: &mut Fonts, scale: i32) -> (BoxGeometry, Vec<u8>, (u32, u32)) {
    let mut g = geometry(f, (1920, 1080), scale);
    g.cells = (10, 3);
    g.size = alpheus_paint::overlay::box_size(10, 3, g.advance, g.row_height, scale, &g.frame);
    let size = (g.size.0 * scale as u32, g.size.1 * scale as u32);
    let mut px = vec![7u8; size.0 as usize * (size.1 as usize + 1) * 4];
    let len = px.len();
    px[len - size.0 as usize * 4..].fill(9);
    (g, px, size)
}

#[test]
fn a_painted_buffer_keeps_each_glyph_in_its_cell_and_nothing_outside_the_frame() {
    let mut f = fonts();
    let theme = Theme::default();
    let bg = rgb(Color::Reset, Side::Bg, &theme);
    for scale in [1, 2] {
        let (g, mut px, size) = canvas(&mut f, scale);
        let buf = buffer(|b| {
            b[(2, 1)].set_symbol("X").set_style(Style::default().fg(Color::Rgb(250, 250, 10)).bg(Color::Rgb(10, 20, 200)));
        });
        paint(&mut f, &buf, &theme, BORDER, &g, &mut px);
        let fr = g.painted_frame();
        let x = (fr.side + cell_edge(2, g.advance), fr.side + cell_edge(3, g.advance));
        let y = (fr.top + g.row_height, fr.top + 2 * g.row_height);
        let (mut blue, mut ink) = (0, 0);
        for yy in 0..size.1 {
            for xx in 0..size.0 {
                let p = pixel(&px, size.0, xx, yy).unwrap();
                let in_cell = (x.0..x.1).contains(&xx) && (y.0..y.1).contains(&yy);
                if p == BLUE {
                    assert!(in_cell, "scale {scale}: blue outside cell (2,1) at {xx},{yy}");
                    blue += 1;
                } else if in_cell && p != bg {
                    ink += 1;
                } else if !in_cell
                    && p != bg
                    && p != BORDER
                    && (xx >= fr.stroke.max(fr.radius) && xx + fr.stroke.max(fr.radius) <= size.0)
                    && (yy >= fr.stroke.max(fr.radius) && yy + fr.stroke.max(fr.radius) <= size.1)
                {
                    panic!("scale {scale}: stray pixel {p:?} at {xx},{yy}");
                }
            }
        }
        assert!(ink > 10, "scale {scale}: the X is inked");
        assert!(blue > 10, "scale {scale}: the cell's background is blue");
        assert!(blue + ink >= ((x.1 - x.0) * (y.1 - y.0)) as usize, "the whole cell is painted");
        // The frame is drawn at the edge, in the border colour.
        assert_eq!(pixel(&px, size.0, size.0 / 2, 0), Some(BORDER), "scale {scale}: the top stroke");
        // Nothing past the surface: the sentinel row below it is intact.
        let tail = &px[size.0 as usize * size.1 as usize * 4..];
        assert!(tail.iter().all(|b| *b == 9), "scale {scale}: nothing outside the surface");
    }
}

#[test]
fn the_cell_after_a_wide_symbol_paints_no_glyph() {
    let mut f = fonts();
    let theme = Theme::default();
    let style = Style::default().fg(Color::Rgb(250, 250, 10)).bg(Color::Rgb(10, 20, 200));
    for scale in [1, 2] {
        let (g, mut with_stale, _) = canvas(&mut f, scale);
        let mut without = with_stale.clone();
        let stale = buffer(|b| {
            b[(2, 1)].set_symbol("漢").set_style(style);
            b[(3, 1)].set_symbol("M").set_style(style);
        });
        let blank = buffer(|b| {
            b[(2, 1)].set_symbol("漢").set_style(style);
            b[(3, 1)].set_symbol(" ").set_style(style);
        });
        assert_eq!(Span::raw("漢").width(), 2);
        paint(&mut f, &stale, &theme, BORDER, &g, &mut with_stale);
        paint(&mut f, &blank, &theme, BORDER, &g, &mut without);
        assert!(with_stale == without, "scale {scale}: the shadow cell's old content is not drawn");
    }
}
