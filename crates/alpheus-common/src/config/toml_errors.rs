//! A refused TOML file's error: its line, its quoted values hidden.

/// A TOML error as logged: its message unquoted and the line it is on (from its span; no text of
/// the file). A refused command names no key, so the line is what says where to look.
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
