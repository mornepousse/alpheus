//! The words of a configuration error: its line, its values hidden, and what the screen says.

/// How the warning of a file that is kept and applied starts (`BarConfig::load`): a section was
/// dropped, the rest is in use. An invalid file's starts with `bar.toml invalid: `.
pub const KEPT: &str = "bar.toml: ";

/// A TOML error as logged: its message unquoted and the line it is on (from its span; no text of
/// the file).
pub fn with_line(text: &str, e: &toml::de::Error) -> String {
    match e.span() {
        Some(span) => at_line(text, span.start, e.message()),
        None => unquoted(e.message()),
    }
}

/// `message` unquoted, with the line of byte `offset` in `text`: `<message>, line <n>`.
pub fn at_line(text: &str, offset: usize, message: &str) -> String {
    let line = 1 + text.as_bytes().iter().take(offset).filter(|b| **b == b'\n').count();
    format!("{}, line {line}", unquoted(message))
}

/// `message` with every double-quoted run (backslash escapes honoured) replaced by `"…"`: toml
/// quotes the offending value in a type error (`invalid type: string "…"`), and a `run` written as
/// one string can hold a secret the log must not get. The error kind and the key names stay.
pub fn unquoted(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut chars = message.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            out.push(c);
            continue;
        }
        out.push_str("\"…\"");
        while let Some(q) = chars.next() {
            match q {
                '\\' => {
                    chars.next();
                }
                '"' => break,
                _ => {}
            }
        }
    }
    out
}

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
