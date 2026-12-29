//! `BoxAt`, the checkbox of a line: where it sits and whether it is ticked.
//!
//! Never: panic, log, or slice a string by range (only `str::get`).
//! See: docs/features/notes.md

/// A checkbox in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxAt {
    /// The byte offset of the `[` in the line.
    pub start: usize,
    pub ticked: bool,
}

/// The box of one logical line (no `\n` in `line`): after leading spaces, `[ ] `, `[x] ` or `[X] `,
/// the trailing space required.
pub fn box_of(line: &str) -> Option<BoxAt> {
    let rest = line.trim_start_matches(' ');
    let start = line.len() - rest.len();
    let mut chars = rest.chars();
    if chars.next() != Some('[') {
        return None;
    }
    let ticked = match chars.next()? {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    (chars.next() == Some(']') && chars.next() == Some(' ')).then_some(BoxAt { start, ticked })
}

/// An unticked box with its space, as typed text (spelled in chars: the pure parts' index ban reads
/// a quoted bracket as an index).
pub fn new_box() -> String {
    ['[', ' ', ']', ' '].iter().collect()
}
