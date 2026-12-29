//! A text as the pad keeps it: newlines made one, tabs made spaces, controls dropped.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

/// What Tab inserts.
pub const TAB: &str = "    ";

/// `s` as the pad keeps it: `\r\n` and `\r` become `\n`, a tab four spaces, every other
/// control is dropped.
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\n' => out.push('\n'),
            '\t' => out.push_str(TAB),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}
