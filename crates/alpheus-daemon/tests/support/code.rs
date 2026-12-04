//! The source scanners of the guardrail tests: a file's production code with the tests gone
//! (`production_code`), with the comments gone too (`production_code_without_comments`), and the
//! blanked view both are read through. Shared by `guardrails.rs` and `guardrails_polkit.rs`.

/// Production code of a file: everything EXCEPT the item that follows each
/// `#[cfg(test)]` (a function, a `mod tests { … }` module, a fixture module
/// like `sources/hypr.rs::fake`…, or a brace-less one like
/// `sources/dbus/mod.rs`'s `pub mod fake;`, pointing at a separate file),
/// whatever its name or place in the file — not just "the last
/// `#[cfg(test)]`, necessarily a trailing test module": `compositor/mod.rs`
/// and `sources/hypr.rs` each have TWO, and nothing guarantees some future
/// file won't have one in the middle. Finds the end of the item by counting
/// braces (correct even nested), not by cutting at the first `#[cfg(test)]`
/// found (that would also, wrongly, have erased everything after it in the
/// file, test or not).
///
/// The marker, the braces and the semicolon are looked for in `blanked(text)`, where every comment
/// and every literal is spaces: only the code's own braces count, and the offsets found index
/// `text` itself, which is what is sliced.
pub fn production_code(text: &str) -> String {
    let view = blanked(text);
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    while let Some(i) = view[done..].find("#[cfg(test)]").map(|i| done + i) {
        out.push_str(&text[done..i]);
        let marker_end = i + "#[cfg(test)]".len();
        let after_marker = &view[marker_end..];
        let open = after_marker.find('{');
        let semi = after_marker.find(';');
        // A field (`#[cfg(test)] built: usize,` in a struct or a struct literal) ends at its comma, or
        // at the `}` that closes the list: without this the next `{` would be taken for its body and
        // the whole following item stripped.
        if let Some(end) = field_end(after_marker).filter(|e| open.is_none_or(|o| *e < o) && semi.is_none_or(|s| *e < s)) {
            done = marker_end + end;
            continue;
        }
        // A brace-less item (`pub mod fake;`, a `use`, a unit struct…) ends
        // at its `;`: stop there rather than let `find('{')` run past it
        // into some later, unrelated item's brace — which would wrongly
        // also strip every real item in between as if it were the test one.
        let ends_at_semicolon = match (open, semi) {
            (Some(o), Some(s)) => s < o,
            (Some(_), None) => false,
            (None, _) => true,
        };
        if ends_at_semicolon {
            done = match semi {
                Some(s) => marker_end + s + 1,
                // No `;` and no `{` anywhere after the marker (end of
                // file): nothing left to strip.
                None => text.len(),
            };
            continue;
        }
        let open = open.expect("ends_at_semicolon is false only when `open` is Some");
        let mut depth = 0u32;
        let mut relative_end = None;
        for (j, c) in after_marker[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        relative_end = Some(open + j + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        // Brace never closed: should not happen in Rust that compiles, but
        // stripping to the end of the file rather than panicking on a
        // malformed one remains the safest choice for a guardrail.
        done = relative_end.map_or(text.len(), |f| marker_end + f);
    }
    out.push_str(&text[done..]);
    out
}

/// Where the field that starts `after` ends, when it is one: the offset just past its comma, or of the
/// `}` that closes the list. Commas inside `()`, `[]` and `<>` (generics, tuples) do not end it.
fn field_end(after: &str) -> Option<usize> {
    let (mut nesting, mut previous) = (0i32, ' ');
    for (i, c) in after.char_indices() {
        match c {
            '(' | '[' | '<' => nesting += 1,
            ')' | ']' => nesting -= 1,
            '>' if previous != '-' => nesting -= 1,
            ',' if nesting <= 0 => return Some(i + 1),
            '}' => return Some(i),
            '{' | ';' => return None,
            _ => {}
        }
        previous = c;
    }
    None
}

/// Blanks `out` for one character of a comment or a literal: a space per byte, so the copy keeps
/// `text`'s byte offsets, and a newline as it is, so line numbers keep their meaning.
fn blank(out: &mut String, c: char) {
    if c == '\n' {
        out.push('\n');
    } else {
        for _ in 0..c.len_utf8() {
            out.push(' ');
        }
    }
}

/// `text` with every comment and every literal blanked out, byte for byte: the copy `production_code`
/// searches, while it slices `text` itself at the offsets found. Same length, and the two agree
/// byte for byte everywhere a search can land (inside a blanked run there is nothing but spaces and
/// newlines), so an offset of one is an offset of the other.
///
/// Why not search the text itself: a `{`, a `;` or the test marker written inside a string, a char
/// literal or a comment is not the code's, and counting it moved the end of a test item — far
/// enough, when it was unbalanced, to take every real item after it out of the production view.
/// `compositor/mango.rs`'s fixture (`r#"{"monitors":["#`) is such a string, and a comment that
/// spells the test-configuration attribute out is such a comment.
///
/// The literal shapes are `without_comments`', which this follows: a raw string (`r"…"`, `r#"…"#`,
/// and the byte and C forms) has no escape rule and ends at the quote followed by as many `#` as
/// opened it; a plain string ends at its first unescaped quote; a char literal is one character, an
/// escape, or neither (a lifetime, which has no closing quote).
fn blanked(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match (c, next) {
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    blank(&mut out, chars[i]);
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                let mut depth = 0;
                while i < chars.len() {
                    match (chars[i], chars.get(i + 1).copied()) {
                        ('/', Some('*')) => {
                            depth += 1;
                            out.push_str("  ");
                            i += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            out.push_str("  ");
                            i += 2;
                            if depth == 0 {
                                break;
                            }
                        }
                        (n, _) => {
                            blank(&mut out, n);
                            i += 1;
                        }
                    }
                }
            }
            ('r', _) if raw_string_opens(&chars, i) => {
                let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
                let quote = i + 1 + hashes;
                for &ch in &chars[i..=quote] {
                    blank(&mut out, ch);
                }
                i = quote + 1;
                while i < chars.len() {
                    let closes = chars[i] == '"' && chars.len() > i + hashes && chars[i + 1..=i + hashes].iter().all(|&c| c == '#');
                    if closes {
                        for &ch in &chars[i..=i + hashes] {
                            blank(&mut out, ch);
                        }
                        i += hashes + 1;
                        break;
                    }
                    blank(&mut out, chars[i]);
                    i += 1;
                }
            }
            ('"', _) => {
                blank(&mut out, c);
                i += 1;
                while i < chars.len() {
                    blank(&mut out, chars[i]);
                    i += 1;
                    if chars[i - 1] == '\\' && i < chars.len() {
                        blank(&mut out, chars[i]);
                        i += 1;
                    } else if chars[i - 1] == '"' {
                        break;
                    }
                }
            }
            ('\'', _) => {
                let len = match (next, chars.get(i + 2).copied()) {
                    (Some('\\'), _) => chars.get(i + 3..).and_then(|rest| rest.iter().position(|&q| q == '\'')).map(|p| p + 4),
                    (Some(_), Some('\'')) => Some(3),
                    _ => None,
                };
                let len = len.unwrap_or(1);
                for &ch in &chars[i..i + len] {
                    blank(&mut out, ch);
                }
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

/// Whether the `r` at `i` opens a raw string: `r`, then any number of `#`, then a quote, and
/// nothing before it that would make it the last letter of an identifier — `b` is allowed, since
/// `br"…"` is the byte form and `cr"…"` the C one, as long as that letter itself starts a token.
pub fn raw_string_opens(chars: &[char], i: usize) -> bool {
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

/// `text` without its comments (`//`, `///`, `//!` to the end of the line, and `/* … */` blocks),
/// for the guardrails that read code: a comment naming a call must not satisfy them, nor a
/// comment holding `fn ` or a brace move the function a line belongs to. Newlines stay, so line
/// numbers keep their meaning. String and char literals are skipped over, so a `//` inside a URL
/// string is not a comment. A raw string (`r"…"`, `r#"…"#`, and the byte and C forms `br`, `cr`) is
/// copied whole, with no escape rule, so neither a `//` nor a quote inside one is read as anything
/// else. Braces inside a literal are kept, and harmless: `production_code` counts braces in
/// `blanked`, where a literal is spaces, so an unbalanced one inside a test item cannot move the
/// end of that item (`a_brace_in_a_string_of_a_test_item_leaves_the_production_code_alone`).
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
            // A raw string (`r"…"`, `r#"…"#`, and the byte forms `br"…"`): copied whole. It has no
            // escape rule, so a backslash before its closing quote does not escape it, and a `//`
            // or a `/*` inside one is text, not a comment. It ends at the first quote followed by
            // as many `#` as opened it.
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

/// A file's production code with its comments gone: the view every scan that reads code is given —
/// what calls what, which function owns a line, how many times a call appears, and what a log line
/// carries. `production_code` keeps the comments, so without this a call named in a comment would
/// satisfy such a scan, and a `fn ` or a brace inside one would move the boundaries `function_body`
/// and `popup_ops_row` find.
///
/// Not for the scans that forbid a token outright (`.unwrap()`, `thread::`, `spawn(`, a leak form
/// such as `{key:?}`): those are given `production_code`, comments and all, so the token appears in
/// neither the code nor a comment (docs/STYLE.md, rule 1, which tells a comment to say it in words
/// instead). A test that does both keeps both views, and `both_bodies` is the shorthand when the
/// second view is one function's body.
///
/// The log guardrails (the Shield's, the VPN's, the camera's, Bluetooth's, the clipboard's, the
/// notepad's, the hooks' and the Tools menu's) read this view: what a line really carries is a
/// question about the code, and a comment that shows a line which would leak — the very thing a
/// page or a header may need to explain — is not one.
///
/// The comments go first, and `production_code` blanks whatever is left of a comment or a literal
/// before it counts a brace, so neither view can be fooled by a test marker, a brace or a
/// semicolon that is not the code's
/// (`a_brace_in_a_comment_of_a_test_item_leaves_the_production_code_alone`,
/// `a_cfg_test_marker_inside_a_literal_or_a_comment_strips_nothing`).
pub fn production_code_without_comments(text: &str) -> String {
    production_code(&without_comments(text))
}
