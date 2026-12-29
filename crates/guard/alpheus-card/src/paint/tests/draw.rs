//! Tests of the card's pixels.

use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::resolved::resolve_dir;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::pixels::pixel;

use super::super::draw::*;
use super::super::style::ROW_HEIGHT;
use crate::card::picture::{Picture, QUIET, module_px};
use crate::card::span::Span;
use crate::card::tone::Tone;
use crate::card::view::COLUMNS;

fn fonts() -> Fonts {
    Fonts::load(&FontConfig::default(), ROW_HEIGHT).expect("a monospace font (nix develop)").0
}

#[test]
fn paint_fills_the_card_inks_the_text_and_rounds_the_corners() {
    let (mut fonts, roles) = (
        fonts(),
        resolve_dir(std::path::Path::new("/nonexistent-alpheus-theme"), &alpheus_common::theme::saved::ThemeSaved::default(), || None)
            .1
            .roles,
    );
    let rows = vec![vec![Span { text: "Hello".into(), tone: Tone::Text }], vec![Span { text: String::new(), tone: Tone::Dim }]];
    let (w, h) = card_size(&mut fonts, rows.len(), None, 1);
    let mut px = vec![0u8; (w * h * 4) as usize];
    paint(&mut fonts, &roles, &rows, None, &mut px, w, h, 1);
    assert_eq!(pixel(&px, w, w / 2, h - 1 - 8), Some(roles.popup_bg), "the empty part is the background");
    assert_eq!(&px[..4], &[0, 0, 0, 0], "the corner outside the rounded frame stays transparent");
    let inked = (0..w * h).filter(|i| pixel(&px, w, i % w, i / w).is_some_and(|p| p == roles.fg)).count();
    assert!(inked > 0, "the text is drawn in fg");
}

#[test]
fn card_size_grows_with_the_rows_and_the_scale() {
    let mut fonts = fonts();
    let (w1, h1) = card_size(&mut fonts, 7, None, 1);
    let (_, h2) = card_size(&mut fonts, 8, None, 1);
    assert!(h2 > h1 && w1 > 0);
    let (w2, _) = card_size(&mut fonts, 7, None, 2);
    assert!(w2 >= w1 - 1 && w2 <= w1 + 1, "same logical width at scale 2: {w1} vs {w2}");
}

const WHITE: Rgb = Rgb(255, 255, 255);
const BLACK: Rgb = Rgb(0, 0, 0);

fn roles() -> Roles {
    resolve_dir(std::path::Path::new("/nonexistent-alpheus-theme"), &alpheus_common::theme::saved::ThemeSaved::default(), || None).1.roles
}

/// A card of two empty rows with `picture` under the first, painted at `scale`: the buffer and its size.
fn tiled(picture: &Picture, scale: i32) -> (Vec<u8>, u32, u32) {
    let (mut fonts, roles) = (fonts(), roles());
    let rows = vec![vec![Span { text: String::new(), tone: Tone::Title }], vec![Span { text: String::new(), tone: Tone::Dim }]];
    let (w, h) = card_size(&mut fonts, rows.len(), Some(picture.size()), scale);
    let (w, h) = (w * scale as u32, h * scale as u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    paint(&mut fonts, &roles, &rows, Some((picture, 0)), &mut px, w, h, scale);
    (px, w, h)
}

/// The box round the pixels of `ink` inside the card's interior (clear of the frame): (x0, y0, x1, y1) exclusive.
fn bounds(px: &[u8], w: u32, h: u32, ink: Rgb) -> (u32, u32, u32, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 12..h - 12 {
        for x in 12..w - 12 {
            if pixel(px, w, x, y) == Some(ink) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    (x0, y0, x1, y1)
}

fn module_of(size: u16, scale: i32) -> u32 {
    let mut fonts = fonts();
    let room = (f32::from(COLUMNS) * fonts.advance(scale)).ceil() as u32;
    module_px(room, size)
}

#[test]
fn the_quiet_zone_is_white_on_every_side() {
    let picture = Picture::new(21, std::iter::repeat_n(true, 21 * 21)).unwrap();
    let (px, w, h) = tiled(&picture, 1);
    let m = module_of(21, 1);
    let (x0, y0, x1, y1) = bounds(&px, w, h, BLACK);
    assert_eq!((x1 - x0, y1 - y0), (21 * m, 21 * m), "every module is the same whole size");
    let (wx0, wy0, wx1, wy1) = bounds(&px, w, h, WHITE);
    let q = u32::from(QUIET) * m;
    assert_eq!((wx0, wy0, wx1, wy1), (x0 - q, y0 - q, x1 + q, y1 + q), "four modules of white on each side");
    for y in wy0..wy1 {
        for x in wx0..wx1 {
            let inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
            assert_eq!(pixel(&px, w, x, y), Some(if inside { BLACK } else { WHITE }), "({x}, {y})");
        }
    }
}

#[test]
fn black_and_white_under_a_dark_theme() {
    let roles = roles();
    let picture = Picture::new(21, (0..441).map(|i| i % 3 == 0)).unwrap();
    let (px, w, h) = tiled(&picture, 1);
    let (x0, y0, x1, y1) = bounds(&px, w, h, WHITE);
    assert!(roles.popup_bg != WHITE && roles.fg != BLACK, "the theme is neither black nor white");
    for y in y0..y1 {
        for x in x0..x1 {
            let p = pixel(&px, w, x, y);
            assert!(p == Some(WHITE) || p == Some(BLACK), "no theme colour in the tile: {p:?}");
        }
    }
}

#[test]
fn modules_are_whole_physical_pixels_at_scale_2() {
    // A checkerboard: every module edge is a colour change, so a module that is not whole shows.
    let picture = Picture::new(21, (0..441).map(|i| (i % 21 + i / 21) % 2 == 0)).unwrap();
    let (px, w, h) = tiled(&picture, 2);
    let m = module_of(21, 2);
    let room_px = (f32::from(COLUMNS) * fonts().advance(2)).ceil() as u32;
    assert_eq!(m, module_px(room_px, 21), "computed on the physical room, not the logical one");
    let (x0, y0, ..) = bounds(&px, w, h, BLACK);
    for j in 0..21u32 {
        for i in 0..21u32 {
            let want = if (i + j) % 2 == 0 { BLACK } else { WHITE };
            for (dx, dy) in [(0, 0), (m - 1, 0), (0, m - 1), (m - 1, m - 1)] {
                assert_eq!(pixel(&px, w, x0 + i * m + dx, y0 + j * m + dy), Some(want), "module ({i}, {j}) at +({dx}, {dy})");
            }
        }
    }
}

#[test]
fn the_card_grows_by_the_tile() {
    let mut fonts = fonts();
    let (w0, h0) = card_size(&mut fonts, 3, None, 1);
    let (w1, h1) = card_size(&mut fonts, 3, Some(21), 1);
    assert_eq!(w1, w0, "a small code fits the card's width");
    assert_eq!(h1 - h0, module_of(21, 1) * 29, "the height grows by the tile");
}

#[test]
fn the_card_widens_for_a_large_code() {
    let mut fonts = fonts();
    let (w0, _) = card_size(&mut fonts, 3, None, 1);
    let (w, _) = card_size(&mut fonts, 3, Some(177), 1);
    let extra = fonts.frame(1).extra().0;
    assert!(w > w0 && w - extra >= 3 * 185, "room for 3 px modules: {w} wide");
}
