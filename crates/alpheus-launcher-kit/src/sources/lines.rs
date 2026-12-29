//! A source's output cut into clean lines, a line split from its path, and the arguments `run` is given.

use super::limits::MAX_SOURCE_LINES;
use alpheus_base::text::invisible;
use alpheus_common::exec::argv::{Argv, ArgvError};
use alpheus_config::launcher::source_config::{LINE_MAX, LINE_PLACEHOLDER};
use std::collections::HashSet;

/// Between the path and the entry: space, U+00B7, space.
pub const SEPARATOR: &str = " \u{b7} ";
/// Between two path segments, as the row shows them.
pub const PATH_JOIN: &str = " \u{203a} ";

/// Control characters (tab and `\r` included) and the invisible formatting characters the
/// notifications remove (`text::invisible`: bidi overrides, zero-width space) removed, the line and
/// paragraph separators turned into a space. Not
/// `text::clean`: it turns a tab into a space and cuts at 256 characters, and the line is what
/// `run` receives.
pub fn clean(text: &str) -> String {
    text.chars().filter(|&c| !c.is_control() && !invisible(c)).map(|c| if matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect()
}

/// (path, entry): the last ` · ` segment is the entry, the ones before it the path, joined with
/// ` › `. Nothing after the last separator: no path, the whole line is the entry. Blank segments
/// of the path are dropped; none left: no path.
pub fn split(line: &str) -> (Option<String>, &str) {
    let Some((path, entry)) = line.rsplit_once(SEPARATOR) else { return (None, line) };
    if entry.trim().is_empty() {
        return (None, line);
    }
    let segments: Vec<&str> = path.split(SEPARATOR).filter(|s| !s.trim().is_empty()).collect();
    if segments.is_empty() {
        return (None, entry);
    }
    (Some(segments.join(PATH_JOIN)), entry)
}

/// A source's output → its lines, in order: at most MAX_SOURCE_LINES read; each decoded as UTF-8
/// (an invalid one skipped) and cleaned (a trailing `\r` goes with the control characters); blank
/// ones and those over LINE_MAX bytes skipped; a repeated line keeps its first place. `cut`: the
/// read was stopped (a kill), so the text after the last newline may be half a line and is dropped.
pub fn lines(bytes: &[u8], cut: bool) -> Vec<String> {
    let mut raw: Vec<&[u8]> = bytes.split(|&b| b == b'\n').collect();
    let last = raw.pop().filter(|l| !l.is_empty());
    if let (Some(l), false) = (last, cut) {
        raw.push(l);
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in raw.into_iter().take(MAX_SOURCE_LINES) {
        let Ok(text) = std::str::from_utf8(r) else { continue };
        let line = clean(text);
        if line.trim().is_empty() || line.len() > LINE_MAX || !seen.insert(line.clone()) {
            continue;
        }
        out.push(line);
    }
    out
}

/// `run` with its one `{line}` element replaced by `line`, whole: element by element, never a
/// substitution inside an argument (launcher.toml refuses one), never a shell.
pub fn run_argv(run: &Argv, line: &str) -> Result<Argv, ArgvError> {
    run.fill(&[(LINE_PLACEHOLDER, line)])
}
