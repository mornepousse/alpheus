//! A dbusmenu label, read without its mnemonics.

use alpheus_base::text::MAX_TEXT;
/// Moved to `text` (shared with the sound model); kept here for the codec and its callers.
use alpheus_base::text::clean;

/// A dbusmenu label: one leading-mnemonic `_` removed per occurrence, `__` → `_`, then `clean`.
pub fn label(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if chars.peek() == Some(&'_') {
            chars.next();
            out.push('_');
        }
        if out.len() > 4 * MAX_TEXT {
            break;
        }
    }
    clean(&out)
}
