//! The comment stripper the comment rules read through: core's own copy of the daemon's guardrail
//! scanner (`without_comments` only), so that no test reads another product's files.

/// Whether the `r` at `i` opens a raw string: `r`, then any number of `#`, then a quote, and
/// nothing before it that would make it the last letter of an identifier — `b` is allowed, since
/// `br"…"` is the byte form and `cr"…"` the C one, as long as that letter itself starts a token.
fn raw_string_opens(chars: &[char], i: usize) -> bool {
    let mut j = i + 1;
    while chars.get(j) == Some(&'#') {
        j += 1;
    }
    if chars.get(j) != Some(&'"') {
        return false;
    }
    let part_of_a_name = |k: Option<usize>| k.and_then(|k| chars.get(k)).is_some_and(|c| c.is_alphanumeric() || *c == '_');
    match i.checked_sub(1) {
        None => true,
        Some(p) if matches!(chars.get(p), Some('b' | 'c')) => !part_of_a_name(i.checked_sub(2)),
        Some(p) => !part_of_a_name(Some(p)),
    }
}

/// `text` without its comments (`//`, `///`, `//!` to the end of the line, and `/* … */` blocks).
/// Newlines stay, so line numbers keep their meaning. String and char literals are skipped over, so
/// a `//` inside a URL string is not a comment. A raw string (`r"…"`, `r#"…"#`, and the byte and C
/// forms `br`, `cr`) is copied whole, with no escape rule, so neither a `//` nor a quote inside one
/// is read as anything else.
pub fn without_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match (c, next) {
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                let mut depth = 0;
                while i < chars.len() {
                    match (chars[i], chars.get(i + 1).copied()) {
                        ('/', Some('*')) => {
                            depth += 1;
                            i += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            i += 2;
                            if depth == 0 {
                                break;
                            }
                        }
                        (n, _) => {
                            if n == '\n' {
                                out.push('\n');
                            }
                            i += 1;
                        }
                    }
                }
            }
            // A raw string: copied whole. It has no escape rule, so a backslash before its closing
            // quote does not escape it, and a `//` or a `/*` inside one is text. It ends at the
            // first quote followed by as many `#` as opened it.
            ('r', _) if raw_string_opens(&chars, i) => {
                let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
                let quote = i + 1 + hashes;
                out.extend(&chars[i..=quote]);
                i = quote + 1;
                while i < chars.len() {
                    let closes = chars[i] == '"' && chars.len() > i + hashes && chars[i + 1..=i + hashes].iter().all(|&c| c == '#');
                    if closes {
                        out.extend(&chars[i..=i + hashes]);
                        i += hashes + 1;
                        break;
                    }
                    out.push(chars[i]);
                    i += 1;
                }
            }
            ('"', _) => {
                out.push(c);
                i += 1;
                while i < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                    if chars[i - 1] == '\\' && i < chars.len() {
                        out.push(chars[i]);
                        i += 1;
                    } else if chars[i - 1] == '"' {
                        break;
                    }
                }
            }
            // A char literal (`'"'`, `'\\n'`, `'x'`) is copied whole; a lifetime has no closing quote.
            ('\'', _) => {
                let len = match (next, chars.get(i + 2).copied()) {
                    (Some('\\'), _) => chars.get(i + 3..).and_then(|rest| rest.iter().position(|&q| q == '\'')).map(|p| p + 4),
                    (Some(_), Some('\'')) => Some(3),
                    _ => None,
                };
                let len = len.unwrap_or(1);
                out.extend(&chars[i..i + len]);
                i += len;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}
