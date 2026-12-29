//! `toml_message`, a refused file's error with its line.

/// `e`'s message with the line of `text` it is on: a refused command names no key, so the line
/// is what says where to look. Never quotes more than serde's own message does.
pub(crate) fn toml_message(text: &str, e: &toml::de::Error) -> String {
    let Some(span) = e.span() else { return e.message().to_string() };
    let line = 1 + text.as_bytes().iter().take(span.start).filter(|b| **b == b'\n').count();
    format!("{}, line {line}", e.message())
}
