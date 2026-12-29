//! `SourceEntry`, one line of a source as the launcher lists it.

use super::lines::split;

/// One line of a source, ready to rank and run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEntry {
    /// Its source's index in `Entries::sources`.
    pub source: usize,
    /// The whole line, cleaned: what `run` receives, and the history key's tail.
    pub line: String,
    /// The last segment: what the row shows first, what typing matches first.
    pub entry: String,
    /// The segments before it, joined with ` › `, shown dimmed; None without a separator.
    pub path: Option<String>,
}

impl SourceEntry {
    pub fn new(source: usize, line: &str) -> SourceEntry {
        let (path, entry) = split(line);
        SourceEntry { source, line: line.to_string(), entry: entry.to_string(), path }
    }
}
