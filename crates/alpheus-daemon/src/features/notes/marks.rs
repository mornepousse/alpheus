//! The marks of a pad's line: which one it carries and where its checkbox sits, read from the text.
//!
//! Never: panic, log, or slice a string by range (only `str::get`).
//! See: docs/features/notes.md

use std::ops::Range;

/// What a logical line is styled as.
#[allow(dead_code)] // Used from Lot 3 (Task 4) of the notes-marks plan; removed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Plain,
    Heading,
    Comment,
    Alert,
    Done,
}

/// A checkbox in a line.
#[allow(dead_code)] // Used from Lot 3 (Task 4) of the notes-marks plan; removed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BoxAt {
    /// The byte offset of the `[` in the line.
    pub(super) start: usize,
    pub(super) ticked: bool,
}

/// The box of one logical line (no `\n` in `line`): after leading spaces, `[ ] `, `[x] ` or `[X] `,
/// the trailing space required.
#[allow(dead_code)] // Used from Lot 3 (Task 4) of the notes-marks plan; removed there.
pub(super) fn box_of(line: &str) -> Option<BoxAt> {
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

/// The mark of one logical line: a ticked box is Done; else, after the spaces and an unticked box,
/// `# ` is Heading, `// ` or `/ ` Comment, `! ` Alert; else Plain.
#[allow(dead_code)] // Used from Lot 3 (Task 4) of the notes-marks plan; removed there.
pub(super) fn mark_of(line: &str) -> Mark {
    let mut rest = line.trim_start_matches(' ');
    if let Some(b) = box_of(line) {
        if b.ticked {
            return Mark::Done;
        }
        rest = rest.get(4..).unwrap_or("").trim_start_matches(' ');
    }
    if rest.starts_with("# ") {
        Mark::Heading
    } else if rest.starts_with("// ") || rest.starts_with("/ ") {
        Mark::Comment
    } else if rest.starts_with("! ") {
        Mark::Alert
    } else {
        Mark::Plain
    }
}

/// The logical line holding byte `at` of `text`, as a byte range (no `\n`); `at` past the end is
/// the last line.
#[allow(dead_code)] // Used from Lot 3 (Task 4) of the notes-marks plan; removed there.
pub(super) fn line_around(text: &str, at: usize) -> Range<usize> {
    let bytes = text.as_bytes();
    let at = at.min(bytes.len());
    let start = bytes.get(..at).and_then(|head| head.iter().rposition(|&b| b == b'\n')).map_or(0, |i| i + 1);
    let end = bytes.get(at..).and_then(|tail| tail.iter().position(|&b| b == b'\n')).map_or(bytes.len(), |i| at + i);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_need_their_space() {
        assert_eq!(mark_of("# title"), Mark::Heading);
        assert_eq!(mark_of("#tag"), Mark::Plain);
        assert_eq!(mark_of("/etc/fstab"), Mark::Plain);
        assert_eq!(mark_of("/ note"), Mark::Comment);
        assert_eq!(mark_of("// note"), Mark::Comment);
        assert_eq!(mark_of("! urgent"), Mark::Alert);
        assert_eq!(mark_of("   ! indented"), Mark::Alert);
        assert_eq!(mark_of("#"), Mark::Plain);
        assert_eq!(mark_of(""), Mark::Plain);
    }

    #[test]
    fn a_box_then_a_mark_and_the_tick_wins() {
        assert_eq!(mark_of("[ ] ! call the garage"), Mark::Alert);
        assert_eq!(mark_of("[x] ! call the garage"), Mark::Done);
        assert_eq!(mark_of("[X] done"), Mark::Done);
        assert_eq!(mark_of("[ ] plain"), Mark::Plain);
        assert_eq!(mark_of("[x]no space"), Mark::Plain);
    }

    #[test]
    fn the_box_sits_after_the_indent() {
        assert_eq!(box_of("  [x] 日本"), Some(BoxAt { start: 2, ticked: true }));
        assert_eq!(box_of("[ ] é"), Some(BoxAt { start: 0, ticked: false }));
        assert_eq!(mark_of("  [x] 日本"), Mark::Done);
        assert_eq!(mark_of("[ ] é"), Mark::Plain);
        assert_eq!(box_of("[ ]"), None);
        assert_eq!(box_of("a [ ] b"), None);
        assert_eq!(box_of("[y] b"), None);
    }

    #[test]
    fn line_around_finds_the_logical_line() {
        let t = "ab\ncd\n";
        assert_eq!(line_around(t, 0), 0..2);
        assert_eq!(line_around(t, 2), 0..2);
        assert_eq!(line_around(t, 4), 3..5);
        assert_eq!(line_around(t, 6), 6..6);
        assert_eq!(line_around(t, 99), 6..6);
        assert_eq!(line_around("", 0), 0..0);
    }
}
