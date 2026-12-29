//! The words of a configuration error: its line, its values hidden, and what the screen says. The
//! first two are in `alpheus_common::config::toml_errors`, shared with `config.toml`'s reading.

/// For the tests of the keys, which hide a value as the file's reading does.
#[cfg(test)]
pub(crate) use alpheus_common::config::toml_errors::unquoted;

/// How the warning of a file that is kept and applied starts (`BarConfig::load`): a section was
/// dropped, the rest is in use. An invalid file's starts with `bar.toml invalid: `.
pub const KEPT: &str = "bar.toml: ";

/// A file's warning as the screen says it: without its `bar.toml invalid: ` (or `launcher.toml …`,
/// or a kept file's `bar.toml: `) prefix, and without the derive's `, expected one of …` list of every valid key or variant, its
/// `, line N` kept; a short expectation (`expected a boolean`) stays, it says how to fix the value.
pub fn screen_text(warning: &str) -> String {
    let mut text = warning.strip_prefix(KEPT).unwrap_or(warning);
    for file in ["bar.toml ", "launcher.toml "] {
        if let Some(rest) = text.strip_prefix(file) {
            text = rest.strip_prefix("invalid: ").unwrap_or(rest);
        }
    }
    let Some((head, tail)) = text.split_once(", expected one of") else { return text.to_string() };
    match tail.rsplit_once(", line ").filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        Some((_, n)) => format!("{head}, line {n}"),
        None => head.to_string(),
    }
}
