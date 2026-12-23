//! The glyphs the popups draw beside the bar: each is the code point its name says, one cell wide.

use super::super::segments::glyphs::*;

#[test]
fn the_media_and_bell_glyphs_are_one_cell_each() {
    assert_eq!([PLAY, PAUSE, SKIP_PREVIOUS, SKIP_NEXT], ['\u{f040a}', '\u{f03e4}', '\u{f04ae}', '\u{f04ad}']);
    assert_eq!([BELL, BELL_OFF], ['\u{f009a}', '\u{f009b}']);
    for g in [PLAY, PAUSE, SKIP_PREVIOUS, SKIP_NEXT, BELL, BELL_OFF] {
        assert_eq!(crate::layout::grid::text_width(&g.to_string()), 1, "{g:?}");
    }
}
