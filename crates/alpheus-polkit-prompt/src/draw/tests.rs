//! Tests of the card's pixels.

use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::settings::resolve_dir;
use alpheus_paint::pixels::pixel;

use super::*;
use crate::card::Tone;
use crate::style::ROW_HEIGHT;

fn fonts() -> Fonts {
    Fonts::load(&FontConfig::default(), ROW_HEIGHT).expect("a monospace font (nix develop)").0
}

#[test]
fn paint_fills_the_card_inks_the_text_and_rounds_the_corners() {
    let (mut fonts, roles) = (fonts(), resolve_dir(std::path::Path::new("/nonexistent-alpheus-theme"), || None).1.roles);
    let rows = vec![vec![Span { text: "Hello".into(), tone: Tone::Text }], vec![Span { text: String::new(), tone: Tone::Dim }]];
    let (w, h) = card_size(&mut fonts, rows.len(), 1);
    let mut px = vec![0u8; (w * h * 4) as usize];
    paint(&mut fonts, &roles, &rows, &mut px, w, h, 1);
    assert_eq!(pixel(&px, w, w / 2, h - 1 - 8), Some(roles.popup_bg), "the empty part is the background");
    assert_eq!(&px[..4], &[0, 0, 0, 0], "the corner outside the rounded frame stays transparent");
    let inked = (0..w * h).filter(|i| pixel(&px, w, i % w, i / w).is_some_and(|p| p == roles.fg)).count();
    assert!(inked > 0, "the text is drawn in fg");
}

#[test]
fn card_size_grows_with_the_rows_and_the_scale() {
    let mut fonts = fonts();
    let (w1, h1) = card_size(&mut fonts, 7, 1);
    let (_, h2) = card_size(&mut fonts, 8, 1);
    assert!(h2 > h1 && w1 > 0);
    let (w2, _) = card_size(&mut fonts, 7, 2);
    assert!(w2 >= w1 - 1 && w2 <= w1 + 1, "same logical width at scale 2: {w1} vs {w2}");
}
