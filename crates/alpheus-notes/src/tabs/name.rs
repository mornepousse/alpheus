//! A tab's name, from the start of its text.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use alpheus_bar::layout::grid;

/// Cells a tab's name takes at most in the title row.
pub const NAME_CELLS: u16 = 12;
/// Bytes of a file read to name its tab.
pub const START_BYTES: u64 = 256;
/// The name of a tab with no text.
pub const NEW_NAME: &str = "new";
/// The name of a tab whose file is not ours to read.
pub const READ_ONLY_NAME: &str = "read only";

/// A line's leading marks, each followed by the blank that sets it apart from a word.
const MARKS: [&str; 4] = ["// ", "# ", "/ ", "! "];

/// What follows a leading box (`[ ]`, `[x]`, `[X]`) when it stands alone as a word.
fn after_box(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('[')?.strip_prefix([' ', 'x', 'X'])?.strip_prefix(']')?;
    (rest.is_empty() || rest.starts_with(' ')).then_some(rest)
}

/// What a line says once its leading spaces and one mark or box are gone.
fn without_mark(line: &str) -> &str {
    let line = line.trim_start_matches(' ');
    if let Some(rest) = after_box(line) {
        return rest;
    }
    for mark in MARKS {
        if let Some(rest) = line.strip_prefix(mark) {
            return rest;
        }
        if line.trim_end() == mark.trim_end() {
            return "";
        }
    }
    line
}

/// The tab's name from the start of its text: its first line with something on it, a mark or box
/// and leading spaces left out, cut to `NAME_CELLS`; `new` when no line has anything.
pub fn name_of(start: &str) -> String {
    start
        .lines()
        .map(|line| without_mark(line).trim())
        .find(|line| !line.is_empty())
        .map_or_else(|| NEW_NAME.to_string(), |line| grid::truncate::truncate(line, NAME_CELLS))
}
