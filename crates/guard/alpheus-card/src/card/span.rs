//! `Span`, a piece of a row with its tone, and the wipe of the rows a card showed.

use super::tone::Tone;

#[derive(Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub tone: Tone,
}

pub(super) fn span(text: impl Into<String>, tone: Tone) -> Span {
    Span { text: text.into(), tone }
}

/// Zeroes the text of every span: the rows of a card that showed a password are not left on the heap.
pub fn wipe_rows(rows: &mut [Vec<Span>]) {
    for s in rows.iter_mut().flatten() {
        // SAFETY: zero bytes are valid UTF-8, so the String stays well formed.
        crate::secret::wipe_bytes(unsafe { s.text.as_bytes_mut() });
    }
}
