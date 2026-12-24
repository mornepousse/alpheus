//! The launcher's query history, opt-in (`query_history`, 0 by default): the searches that led to
//! an action, for Ctrl+R. It is typed text, so it is private state and held to a short list of
//! rules: one line per query, newest first, at most `limit` lines of at most `QUERY_MAX` bytes, in
//! `$XDG_STATE_HOME/alpheus/launcher-queries` (a 0700 folder, a 0600 file, renamed over the old
//! one: `state_file`). With the key at 0 the file is never opened, read or written; nothing is
//! resident (the rows are read when Ctrl+R is pressed, and dropped with the sheet).
//!
//! Never:
//! - keep a query that led nowhere (Esc), or one typed in a special prefix, a script menu, a
//!   password prompt, the Tools menu or the calculator (`keeps`), nor one that starts with a space
//!   (the way to search without a trace);
//! - put a query in an argv or a log line (`run` and `activate` log fixed words only);
//! - write the file from anywhere else (`the_query_history_is_written_only_by_queries_rs`).
//!
//! See: docs/features/launcher.md, docs/decisions.md ("The query history is opt-in").

use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::model::{Activation, Origin};
use alpheus_base::state_file::{PrivateRead, read_private, write_private};
use std::io;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "launcher-queries";
/// The longest query kept, in bytes.
pub const QUERY_MAX: usize = 256;

/// The kept queries, the most recent first. `limit` 0 is the history off.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Queries {
    rows: Vec<String>,
    limit: usize,
}

/// A line the file may hold: not empty, short, no control character (a newline would split it).
fn valid(q: &str) -> bool {
    !q.is_empty() && q.len() <= QUERY_MAX && !q.chars().any(char::is_control)
}

impl Queries {
    /// The file's rows, at most `limit` of them. Absent, unreadable, not ours: empty. `limit` 0:
    /// empty, the file not opened. At most `limit × (QUERY_MAX + 1)` bytes are read; a line over
    /// `QUERY_MAX`, with a control character or not UTF-8 is skipped, and so is a repeat.
    pub fn load(path: &Path, limit: usize) -> Queries {
        Self::read(path, limit).0
    }

    /// `load` for a read-modify-write: `None` when the file exists but cannot be read or is not
    /// ours (`Failed`, `NotOurs`), so the caller skips the write and never replaces the history
    /// with one row. Absent, or off (`limit` 0): `Some` of an empty list.
    pub fn load_for_update(path: &Path, limit: usize) -> Option<Queries> {
        let (q, readable) = Self::read(path, limit);
        readable.then_some(q)
    }

    fn read(path: &Path, limit: usize) -> (Queries, bool) {
        let mut rows: Vec<String> = Vec::new();
        let Some((dir, name)) = split(path).filter(|_| limit > 0) else { return (Queries { rows, limit }, true) };
        let cap = limit.saturating_mul(QUERY_MAX + 1) as u64;
        let (bytes, cut) = match read_private(dir, name, cap) {
            PrivateRead::Bytes(b) => (b, false),
            PrivateRead::TooLarge(b) => (b, true),
            PrivateRead::Absent => return (Queries { rows, limit }, true),
            PrivateRead::Failed | PrivateRead::NotOurs => return (Queries { rows, limit }, false),
        };
        // Cut at the cap: the last line may be partial, a shorter query that looks valid.
        let whole = if cut { bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1) } else { bytes.len() };
        for line in bytes.get(..whole).unwrap_or_default().split(|&b| b == b'\n') {
            let Ok(q) = std::str::from_utf8(line) else { continue };
            if valid(q) && !rows.iter().any(|r| r == q) {
                rows.push(q.to_string());
            }
        }
        rows.truncate(limit);
        (Queries { rows, limit }, true)
    }

    pub fn rows(&self) -> &[String] {
        &self.rows
    }

    /// `q` on top, an older copy removed, the oldest past `limit` dropped. Off, or a query that
    /// would break the file: nothing.
    pub fn record(&mut self, q: &str) {
        if self.limit == 0 || !valid(q) {
            return;
        }
        self.rows.retain(|r| r != q);
        self.rows.insert(0, q.to_string());
        self.rows.truncate(self.limit);
    }

    pub fn forget(&mut self, q: &str) {
        self.rows.retain(|r| r != q);
    }

    /// Atomic and private (`state_file::write_private`). Off: `Ok(())`, nothing touched.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if self.limit == 0 {
            return Ok(());
        }
        let (dir, name) = split(path).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "queries path without a file name"))?;
        let mut text = String::new();
        for r in &self.rows {
            text.push_str(r);
            text.push('\n');
        }
        write_private(dir, name, text.as_bytes())?;
        // `write_private` clears its own temporary only: a dead process's would keep a forgotten query.
        alpheus_launcher_kit::usage::history::stale::remove_stale_with_prefix(dir, &[".", name, "."].concat());
        Ok(())
    }
}

/// `state_dir/launcher-queries`, only with the history on (`query_history` above 0).
pub fn path_for(limit: usize, state_dir: &Path) -> Option<PathBuf> {
    (limit > 0).then(|| state_dir.join(FILE_NAME))
}

fn split(path: &Path) -> Option<(&Path, &str)> {
    Some((path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")), path.file_name()?.to_str()?))
}

/// The five tabs whose searches are kept; the other modes (script, calculator, clipboard, Tools,
/// processes) keep none, so Ctrl+R has nothing to recall there.
pub fn tab_keeps(mode: Mode) -> bool {
    matches!(mode, Mode::All | Mode::Apps | Mode::Windows | Mode::Commands | Mode::Files)
}

/// Whether the search that ended in `activation` is kept: only a plain search of the app launcher
/// (`origin` Apps), in one of the five tabs, not entered through a prefix (`by_prefix`, or `prefixed`:
/// `?`, `:`, `$`, `"`), not empty, not starting with a space, at most `QUERY_MAX` bytes; and not an
/// activation that runs typed text (`Shell`), answers a script (`Choose`), a clipboard row, a Tools
/// row, nor a calculator row (`source`, not the activation: the calculator and a symbol both copy).
pub fn keeps(
    query: &str,
    mode: Mode,
    by_prefix: bool,
    origin: Origin,
    source: Option<Source>,
    activation: &Activation,
    prefixed: bool,
) -> bool {
    origin == Origin::Apps
        && tab_keeps(mode)
        && !by_prefix
        && !prefixed
        && !query.starts_with(' ')
        && valid(query)
        && !matches!(activation, Activation::Shell { .. } | Activation::Choose { .. } | Activation::Clip { .. } | Activation::Tool(_))
        && source != Some(Source::Calc)
}

#[cfg(test)]
mod tests;
