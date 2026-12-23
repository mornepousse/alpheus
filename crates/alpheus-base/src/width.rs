//! The width of a text in cells, in one place.
//!
//! The grid (`alpheus_surface::grid`) writes with these and the config checks a glyph with them, so
//! that what a key accepts is what a cell will hold: the same recomposition to NFC, the same width
//! for a control character.
//!
//! Never:
//! - measure a text any other way: a second rule would let a width announced here differ from the
//!   one `Grid::write` writes;
//! - allocate to measure: `nfc_chars` reads an NFC text in place.
//!
//! See: `alpheus_surface::grid` (`Grid::write`, `truncate`), docs/features/bar.md.

use std::str::Chars;
use unicode_normalization::{IsNormalized, Recompositions, UnicodeNormalization, is_nfc_quick};
use unicode_width::UnicodeWidthChar;

/// C0/C1 controls, and Unicode line/paragraph separators (U+2028, U+2029):
/// a width of 1 according to `unicode-width`, but nothing to show as-is in a
/// cell. Treated the same everywhere (`char_width` and `Grid::write`) so
/// they never disagree on their width.
pub fn is_displayed_control(c: char) -> bool {
    c.is_control() || c == '\u{2028}' || c == '\u{2029}'
}

/// Displayed width: a control character (or treated as one, see
/// `is_displayed_control`) becomes a space (1), a combining mark takes no
/// cell (0), CJK and emoji take 2.
pub fn char_width(c: char) -> u16 {
    if is_displayed_control(c) { 1 } else { c.width().unwrap_or(0) as u16 }
}

/// Iterates the characters of `s` recomposed to NFC (decomposed accents,
/// coming from macOS for example, recomposed to precomposed form):
/// `text_width`, `truncate` and `Grid::write` all three see this same text,
/// so the announced width stays what is actually written. A combining mark
/// with no precomposed form (e.g. `q\u{301}`) cannot be recomposed: it stays
/// alone in the stream, and so is always skipped further on (width 0),
/// so the text still reads as it was written.
pub enum NfcChars<'a> {
    /// `s` is already NFC (the case of nearly all titles): no allocation, we
    /// read its characters directly.
    Direct(Chars<'a>),
    /// `s` is decomposed: we go through the recomposition iterator (still
    /// without an intermediate `String`).
    Recompose(Recompositions<Chars<'a>>),
}

impl<'a> Iterator for NfcChars<'a> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        match self {
            NfcChars::Direct(it) => it.next(),
            NfcChars::Recompose(it) => it.next(),
        }
    }
}

/// The characters of `s` in NFC, without an allocation when `s` already is.
pub fn nfc_chars(s: &str) -> NfcChars<'_> {
    if is_nfc_quick(s.chars()) == IsNormalized::Yes { NfcChars::Direct(s.chars()) } else { NfcChars::Recompose(s.nfc()) }
}

/// The cells `s` takes once recomposed, saturating.
pub fn text_width(s: &str) -> u16 {
    nfc_chars(s).map(char_width).fold(0u16, u16::saturating_add)
}
