//! The `[[sources]]` tables of launcher.toml: menu scripts whose lines the launcher searches.

use serde::Deserialize;

/// At most this many `[[sources]]`.
pub const MAX_SOURCES: usize = 8;
/// A source's name: 1 to NAME_MAX characters (not bytes).
pub const NAME_MAX: usize = 32;
/// A source's line, cleaned, is at most this many bytes; longer ones are skipped.
pub const LINE_MAX: usize = 512;
/// The one element of `run` replaced by the chosen line, whole: never part of an argument.
pub const LINE_PLACEHOLDER: &str = "{line}";

/// One `[[sources]]` table: a menu script whose lines the launcher searches.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceConfig {
    pub name: String,
    /// Run once per open, without a shell: its standard output's lines are the entries.
    pub list: Vec<String>,
    /// Run when an entry is chosen; its `{line}` element becomes the whole line, one argument.
    pub run: Vec<String>,
}

/// At most MAX_SOURCES; each name 1 to NAME_MAX characters, not blank, without a control character
/// or U+FFFD, unique; `list` and `run`
/// non-empty with a non-blank program; `run[0]` without "{line}"; "{line}" exactly once in `run`,
/// as a whole element (no partial substitution: a line is never split nor reinterpreted).
pub(crate) fn check_sources(sources: &[SourceConfig]) -> Result<(), String> {
    if sources.len() > MAX_SOURCES {
        return Err(format!("sources: {} configured, at most {MAX_SOURCES}", sources.len()));
    }
    for (i, s) in sources.iter().enumerate() {
        let at = format!("sources[{i}]");
        if !(1..=NAME_MAX).contains(&s.name.chars().count()) {
            return Err(format!("{at}.name must be 1 to {NAME_MAX} characters"));
        }
        if s.name.trim().is_empty() {
            return Err(format!("{at}.name must not be blank"));
        }
        // The name is part of every history key of the source ("source:<name>:<line>"), and the
        // history refuses ids holding either: the source's frecency would be silently off.
        if s.name.contains(|c: char| c.is_control() || c == '\u{FFFD}') {
            return Err(format!("{at}.name must not hold a control character or U+FFFD"));
        }
        if sources[..i].iter().any(|o| o.name == s.name) {
            return Err(format!("{at}.name {:?} is used twice", s.name));
        }
        for (key, command) in [("list", &s.list), ("run", &s.run)] {
            if command.first().is_none_or(|p| p.trim().is_empty()) {
                return Err(format!("{at}.{key} empty (expected: [\"program\", \"argument\", …])"));
            }
        }
        if s.run[0].contains(LINE_PLACEHOLDER) {
            return Err(format!("{at}.run[0] (the program) must not contain \"{LINE_PLACEHOLDER}\""));
        }
        let whole = s.run.iter().filter(|a| a.as_str() == LINE_PLACEHOLDER).count();
        let partial = s.run.iter().any(|a| a.contains(LINE_PLACEHOLDER) && a.as_str() != LINE_PLACEHOLDER);
        if whole != 1 || partial {
            return Err(format!("{at}.run must hold \"{LINE_PLACEHOLDER}\" exactly once, as a whole argument"));
        }
    }
    Ok(())
}
