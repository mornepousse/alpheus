//! The key each kind of entry is recorded under in the usage history, and the longest one.

use alpheus_config::launcher::source_config::{LINE_MAX, NAME_MAX};
use alpheus_config::tools::limits::{CHOICE_MAX, TOOL_NAME_MAX};

/// A source entry's id starts so.
pub(super) const SOURCE_PREFIX: &str = "source:";
/// A picked symbol's id starts so: `"sym:<symbol>"`, the neutral symbol alone.
pub(super) const SYMBOL_PREFIX: &str = "sym:";
/// A tool's id starts so: `"tool:builtin:<id>"` or `"tool:user:<category>/<name>[/<choice>]"`.
pub(super) const TOOL_PREFIX: &str = "tool:";
/// A user entry's id starts so: `"tool:user:<category>/<name>[/<choice>]"`.
const TOOL_USER_PREFIX: &str = "tool:user:";
/// The longest source key: "source:" + a name of NAME_MAX four-byte characters + ':' + a line of
/// LINE_MAX bytes (648).
const SOURCE_ID_MAX: usize = SOURCE_PREFIX.len() + 4 * NAME_MAX + 1 + LINE_MAX;
/// The longest tool key: "tool:user:" + a category and an entry name of TOOL_NAME_MAX four-byte
/// characters each, + a fixed choice of CHOICE_MAX four-byte characters, two '/' between.
const TOOL_ID_MAX: usize = TOOL_USER_PREFIX.len() + 4 * TOOL_NAME_MAX + 1 + 4 * TOOL_NAME_MAX + 1 + 4 * CHOICE_MAX;
/// Longer ids are refused (and skipped when read): the longer of the two forms above.
pub const ID_MAX: usize = if SOURCE_ID_MAX > TOOL_ID_MAX { SOURCE_ID_MAX } else { TOOL_ID_MAX };

pub fn app_key(desktop_id: &str) -> String {
    format!("app:{desktop_id}")
}

pub fn command_key(name: &str) -> String {
    format!("cmd:{name}")
}

/// A source entry's id without its prefix: what `History::source_frecency` keys by.
pub fn source_id(name: &str, line: &str) -> String {
    format!("{name}:{line}")
}

/// A source entry's history id: its source's name and its whole line.
pub fn source_key(name: &str, line: &str) -> String {
    format!("{SOURCE_PREFIX}{}", source_id(name, line))
}

/// A picked symbol's history id: the symbol alone, never the query that found it.
pub fn symbol_key(symbol: &str) -> String {
    format!("{SYMBOL_PREFIX}{symbol}")
}
