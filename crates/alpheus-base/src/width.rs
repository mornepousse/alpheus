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

/// Zero-width joiner: it glues the characters on either side of it into one emoji, so a cut may
/// never fall next to it.
const ZWJ: char = '\u{200d}';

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

/// `s` cut to `max` cells, ending with "…" when cut: by display width (as `Grid::write` counts it),
/// never inside a cluster (a combining mark, a variation selector or a skin tone after its base, a
/// ZWJ sequence, a flag's two regional indicators). The text is first put in NFC form (composed
/// characters), as `Grid::write` does. The cut counts width the way the grid does and splits no
/// cluster; see
/// docs/decisions.md, "Media titles are cut by display width, never inside a cluster".
pub fn truncate_title(s: &str, max: u16) -> String {
    let chars: Vec<char> = s.nfc().collect();
    // Display width of a run of characters; `saturating_add` stops at the largest `u16` instead of
    // wrapping round.
    let width = |cs: &[char]| cs.iter().map(|c| char_width(*c)).fold(0u16, u16::saturating_add);
    if width(&chars) <= max {
        return chars.into_iter().collect();
    }
    // One cell is kept for the `…`; with `max` 0 there is no room for anything.
    let Some(budget) = max.checked_sub(1) else { return String::new() };
    let mut out = String::new();
    let mut used = 0u16;
    for cluster in clusters(&chars) {
        let w = width(cluster);
        if used.saturating_add(w) > budget {
            break;
        }
        out.extend(cluster);
        used += w;
    }
    out.push('…');
    out
}

/// `chars` in clusters: a char joins the one before it when it takes no cell (combining marks,
/// variation selectors, ZWJ, tags), is a skin tone modifier, follows a ZWJ, or is the second
/// regional indicator of a flag.
fn clusters(chars: &[char]) -> Vec<&[char]> {
    let mut out = Vec::new();
    // `start`: where the cluster being read begins. `regional`: how many regional indicators it holds.
    let (mut start, mut regional) = (0, 0usize);
    let mut prev: Option<char> = None;
    for (i, &c) in chars.iter().enumerate() {
        let joins = prev == Some(ZWJ) || extends(c) || (is_regional(c) && regional == 1);
        if i > 0 && !joins {
            if let Some(cluster) = chars.get(start..i) {
                out.push(cluster);
            }
            start = i;
            regional = 0;
        }
        if is_regional(c) {
            regional += 1;
        }
        prev = Some(c);
    }
    // The last cluster (none for an empty text).
    if let Some(cluster) = chars.get(start..)
        && !cluster.is_empty()
    {
        out.push(cluster);
    }
    out
}

/// Whether `c` joins the character before it into one cluster: it takes no cell, or it is a skin
/// tone modifier (U+1F3FB to U+1F3FF).
fn extends(c: char) -> bool {
    char_width(c) == 0 || matches!(c, '\u{1f3fb}'..='\u{1f3ff}')
}

/// Whether `c` is a regional indicator letter: two of them in a row make a flag.
fn is_regional(c: char) -> bool {
    matches!(c, '\u{1f1e6}'..='\u{1f1ff}')
}
