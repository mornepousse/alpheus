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
    while let Some((i, len)) = test_marker(&view[done..]).map(|(i, len)| (done + i, len)) {
        out.push_str(&text[done..i]);
        let marker_end = i + len;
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

/// The first test marker of a blanked view, as (offset, length): `#[cfg(test)]`, or the attribute of
/// a test helper that the crates above reach through a `testing` feature
/// (`#[cfg(any(test, feature = "testing"))]`: `alpheus-compositor`'s example state and fake
/// sessions). No binary enables that feature, so the item is a test item exactly as under
/// `#[cfg(test)]`. Only these two spellings: any other `cfg` is production code. The feature's name
/// is a literal, so it is looked for as the blanked view writes it.
fn test_marker(view: &str) -> Option<(usize, usize)> {
    let shared = blanked("#[cfg(any(test, feature = \"testing\"))]");
    let plain = view.find("#[cfg(test)]").map(|i| (i, "#[cfg(test)]".len()));
    let helper = view.find(shared.as_str()).map(|i| (i, shared.len()));
    [plain, helper].into_iter().flatten().min()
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
pub fn blanked(text: &str) -> String {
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
/// finds.
///
/// Not for the scans that forbid a token outright (`.unwrap()`, `thread::`, `spawn(`, a leak form
/// such as `{key:?}`): those are given `production_code`, comments and all, so the token appears in
/// neither the code nor a comment (docs/STYLE.md, rule 6, which tells a comment to say it in words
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

/// The brace-matched body of the first function in `text` whose signature
/// starts with `signature` (e.g. `"fn new_capability("`): same brace-counting
/// approach as `production_code`, reused here to pull out one function's own
/// text instead of stripping every test item. `text` must be comment-free
/// (`production_code_without_comments`): a `fn ` or a brace in a comment would otherwise move both
/// boundaries. `both_bodies` is the exception, and says why.
#[allow(dead_code)]
pub fn function_body<'a>(text: &'a str, signature: &str) -> &'a str {
    let at = text.find(signature).unwrap_or_else(|| panic!("{signature} not found"));
    let open = text[at..].find('{').map(|o| at + o).expect("a function has a body");
    let mut depth = 0u32;
    for (j, c) in text[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open..open + j + 1];
                }
            }
            _ => {}
        }
    }
    panic!("{signature}: body never closes");
}

/// The text of each call of an `openers` name in `code` (`log(`, `note(`): from the name to its
/// closing parenthesis. A longer name (`catalog(`) is not the call. Read comment-free code.
#[allow(dead_code)]
pub fn call_texts(code: &str, openers: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for opener in openers {
        for (i, _) in code.match_indices(opener) {
            if code[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let mut depth = 0usize;
            let call = &code[i..];
            let end = call
                .char_indices()
                .find(|&(_, c)| {
                    depth = (depth + usize::from(c == '(')).saturating_sub(usize::from(c == ')'));
                    c == ')' && depth == 0
                })
                .map_or(call.len(), |(j, _)| j + 1);
            out.push(call[..end].to_string());
        }
    }
    out
}

/// The other direction of a placeholder allowlist: each entry of `list` is interpolated by at least
/// one `openers` call in `code`, so a retired placeholder's permission does not stay open.
#[allow(dead_code)]
pub fn assert_placeholders_reached(list: &[&str], code: &str, openers: &[&str]) {
    let calls = call_texts(code, openers);
    for entry in list {
        assert!(calls.iter().any(|c| c.contains(entry)), "entry never used: {entry}");
    }
}

/// One function's body in both views: the code's own (comments gone, so the braces that bound it
/// are the code's) and the one `production_code` leaves, comments and all. A word list asserted on
/// both is caught either way — by a token written in a comment, and by a comment's brace that would
/// otherwise end the body early and hide the line that follows from the scan.
#[allow(dead_code)]
pub fn both_bodies(text: &str, signature: &str) -> [String; 2] {
    [
        function_body(&production_code_without_comments(text), signature).to_string(),
        function_body(&production_code(text), signature).to_string(),
    ]
}
/// What in `line` indexes by `[...]` in a way that can panic: a `..` between a `[` and its matching
/// `]` (a range slice, `s[a..b]`, `s[a..=b]`), or a bare index (`x[i]`: a `[` right after an
/// identifier character, `)`, `]`, `?`, `}` or a closing quote; attributes follow `#`, macros `!`,
/// array types a space).
#[allow(dead_code)]
pub fn panicking_index(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut open: Vec<usize> = Vec::new();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'[' => {
                let prev = i.checked_sub(1).and_then(|p| bytes.get(p)).copied().unwrap_or(b' ');
                if prev.is_ascii_alphanumeric() || matches!(prev, b'_' | b')' | b']' | b'?' | b'}' | b'"') {
                    return Some(format!("bare index in `{}`", line.trim()));
                }
                open.push(i);
            }
            b']' => {
                if let Some(start) = open.pop()
                    && line.get(start..i).is_some_and(|inner| inner.contains(".."))
                {
                    return Some(format!("range inside brackets in `{}`", line.trim()));
                }
            }
            _ => {}
        }
    }
    None
}

/// Each `log(` call in `text`, whole: from `log(` to the end of its statement (its matching
/// parenthesis, however many lines its arguments take).
#[allow(dead_code)]
pub fn log_calls(text: &str) -> Vec<&str> {
    let mut calls = Vec::new();
    for (at, _) in text.match_indices("log(") {
        let mut depth = 0u32;
        let mut end = text.len();
        for (j, c) in text[at + 3..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = at + 3 + j + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        calls.push(&text[at..end]);
    }
    calls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_comments_drops_comments_and_keeps_code_and_lines() {
        let text = "a(); // self.x(\n/// fn doc(\nb(\"//not\"); /* c { */ d('\"'); e('\\'');\n/* one\ntwo */f<'a>();\n";
        assert_eq!(without_comments(text), "a(); \n\nb(\"//not\");  d('\"'); e('\\'');\n\nf<'a>();\n");
    }

    #[test]
    fn without_comments_keeps_a_raw_string_whole() {
        // `r"…"`, `r#"…"#` and `br"…"`: a `//` or a `/*` inside one is text, its own quote does not end
        // it, and a trailing backslash escapes nothing. An identifier ending in `r` is not one.
        let text = "a(r\"//not a comment\");\nb(r#\"a \" and /* x */\"#);\nc(br\"\\\\\");\nlet bar = \"x\"; // gone\nd();\n";
        assert_eq!(
            without_comments(text),
            "a(r\"//not a comment\");\nb(r#\"a \" and /* x */\"#);\nc(br\"\\\\\");\nlet bar = \"x\"; \nd();\n"
        );
    }

    #[test]
    fn without_comments_reads_every_raw_string_shape() {
        // Two hashes, with a lone `"#` inside the body: only `"##` ends it, so the `//` between them is text.
        let two = "a(r##\"body \"# // not a comment\"##); // gone\n";
        assert_eq!(without_comments(two), "a(r##\"body \"# // not a comment\"##); \n");
        // Three hashes, and a `#` right after a zero-hash close: the trailing `#` is code, not a delimiter.
        assert_eq!(without_comments("a(r###\"x\"###); // gone\n"), "a(r###\"x\"###); \n");
        assert_eq!(without_comments("m!(r\"a\"#); // gone\n"), "m!(r\"a\"#); \n");
        // Empty bodies of both shapes: the quote right after the opening delimiter does not end them early.
        assert_eq!(without_comments("a(r\"\", r#\"\"#); // gone\n"), "a(r\"\", r#\"\"#); \n");
        // A `#` inside the body of a zero-hash raw string.
        assert_eq!(without_comments("a(r\"# /* x */\"); // gone\n"), "a(r\"# /* x */\"); \n");
        // Multi-line: every line kept, nothing inside stripped, the comment after it still goes.
        let lines = "a(r#\"one // two\n/* three */\nfour\"#); // gone\nb();\n";
        assert_eq!(without_comments(lines), "a(r#\"one // two\n/* three */\nfour\"#); \nb();\n");
        // The byte form with hashes, a brace inside, whole.
        assert_eq!(without_comments("a(br#\"{\"k\": 1}\"#); // gone\n"), "a(br#\"{\"k\": 1}\"#); \n");
    }

    /// A raw string that never closes (a half-written file, a bad paste) must not panic and must not
    /// read past the end of the text: it is copied as it stands.
    #[test]
    fn without_comments_survives_an_unterminated_raw_string() {
        assert_eq!(without_comments("a(r\""), "a(r\"");
        assert_eq!(without_comments("a(r#\""), "a(r#\"");
        assert_eq!(without_comments("a(r##\"x\"#"), "a(r##\"x\"#");
        assert_eq!(without_comments("a(r\"x // y\n"), "a(r\"x // y\n");
    }

    #[test]
    fn raw_string_opens_only_on_a_real_opening_delimiter() {
        let opens = |text: &str, i: usize| {
            let chars: Vec<char> = text.chars().collect();
            assert_eq!(chars[i], 'r', "{text}: index {i} is not the r");
            raw_string_opens(&chars, i)
        };
        assert!(opens("r\"x\"", 0), "the first character of the file");
        assert!(opens("(r\"x\")", 1));
        assert!(opens("(r#\"x\"#)", 1));
        assert!(opens("(r###\"x\"###)", 1));
        assert!(opens("(br\"x\")", 2), "the byte form");
        assert!(opens("(cr\"x\")", 2), "the C form (Rust 1.77, and this workspace is newer)");
        assert!(opens("[cr#\"x\"#]", 2));
        assert!(!opens("for r in v {}", 4), "a binding named r");
        assert!(!opens("let r = \"x\";", 4));
        assert!(!opens("foo(bar\"x\")", 6), "an identifier ending in r, quote right after");
        assert!(!opens("foo_br\"x\"", 5), "br at the end of a name is not the byte form");
        assert!(!opens("let r#type = 1;", 4), "a raw identifier");
        assert!(!opens("fn f<'r>(x: &'r str) {}", 6), "a lifetime");
        assert!(!opens("char::from('r')", 12), "a char literal");
        assert!(!opens("r", 0), "an r at the very end of the file");
        assert!(!opens("r#", 0), "hashes with no quote");
    }

    /// A helper behind the `testing` feature is a test item, whatever follows it stays, and no other
    /// `cfg` is taken for the marker: a feature gate alone, or the same text in a string, is
    /// production code.
    #[test]
    fn an_item_behind_the_testing_feature_is_a_test_item_and_nothing_else_is() {
        let text = "#[cfg(any(test, feature = \"testing\"))]\npub mod fake {\n    pub struct Fake {\n        pub socket: u8,\n    }\n}\npub struct Real {\n    pub field: u8,\n}\n";
        let code = production_code(text);
        assert!(!code.contains("Fake") && !code.contains("socket"), "the helper is gone: {code}");
        assert!(code.contains("pub struct Real") && code.contains("pub field"), "the item after it stays: {code}");
        let gated = "#[cfg(feature = \"testing\")]\npub struct Gated {\n    pub a: u8,\n}\n";
        assert_eq!(production_code(gated), gated, "a feature gate alone is production code");
        let other = "#[cfg(any(test, feature = \"fakes\"))]\npub struct Other;\n";
        assert_eq!(production_code(other), other, "only the testing feature");
        let quoted = "const M: &str = \"#[cfg(any(test, feature = \\\"testing\\\"))]\";\nfn real() {}\n";
        assert_eq!(production_code(quoted), quoted, "the marker in a string strips nothing");
    }

    /// The composition's own pins. `production_code` is tested alone above; with the comments stripped
    /// first, a comment between the marker and its item, or one holding the `;` of a brace-less item,
    /// decides nothing. Read the other way round, each of these strips real production code.
    #[test]
    fn a_comment_between_the_cfg_test_marker_and_its_item_keeps_the_production_code() {
        let doc = "#[cfg(test)]\n/// a { in the doc of the test mod\nmod tests {\n    fn t() {}\n}\nfn real() {}\n";
        let code = production_code_without_comments(doc);
        assert!(code.contains("fn real()") && !code.contains("fn t()"), "{code}");
        let semi = "#[cfg(test)] /* a ; in a comment */ mod tests {\n    fn t() {}\n}\nfn real() {}\n";
        let code = production_code_without_comments(semi);
        assert!(code.contains("fn real()") && !code.contains("fn t()"), "the test item does not leak: {code}");
        let brace_less = "#[cfg(test)]\n// a { in a comment\npub mod fake;\nfn real_code() {}\n";
        let code = production_code_without_comments(brace_less);
        assert!(code.contains("fn real_code()") && !code.contains("mod fake"), "a brace-less item ends at its `;`: {code}");
    }

    /// A raw string inside a test item is now parsed before the item is stripped (the comments go
    /// first), so its quotes must not reach the production code that follows it in the same file.
    #[test]
    fn a_raw_string_in_a_test_item_leaves_the_production_code_after_it_alone() {
        let text = "#[cfg(test)]\nmod tests {\n    const T: &str = r#\"a \" quote\"#;\n}\n\
                    fn real() { self.x(); } // self.from_a_comment()\n";
        let code = production_code_without_comments(text);
        assert!(code.contains("self.x()"), "{code}");
        assert!(!code.contains("from_a_comment"), "the comment after the test item's raw string still goes: {code}");
    }

    /// A brace inside a string of a test item is the string's, not the code's: the item ends at its own
    /// closing brace, and the production code after it stays. Two real files hold an unbalanced one —
    /// `compositor/sway.rs`'s test region counts 140 `{` against 139 `}`, and `compositor/mod.rs`'s is
    /// the same — so the old counting never closed their test module and read to the end of the file.
    /// Harmless there, because that module is each file's last item; it would have hidden anything
    /// written after it.
    #[test]
    fn a_brace_in_a_string_of_a_test_item_leaves_the_production_code_alone() {
        for literal in ["r#\"{\"#", "\"{\"", "'{'", "\"}\"", "r##\"a \"# {\"##", "['\\'','{']"] {
            let text = format!("#[cfg(test)]\nmod tests {{\n    let j = {literal};\n}}\nfn real() {{}}\n");
            let code = production_code_without_comments(&text);
            assert!(code.contains("fn real()"), "{literal}: the production code after the test item: {code}");
            assert!(!code.contains("let j"), "{literal}: the test item goes: {code}");
        }
    }

    /// The marker itself, written inside a string or a comment, is not the code's either: nothing is
    /// stripped for it. A comment that spells the test-configuration attribute out is the real case —
    /// one in `deadline.rs` hid the rest of that file from every word list until this was fixed.
    #[test]
    fn a_cfg_test_marker_inside_a_literal_or_a_comment_strips_nothing() {
        let in_string = "const M: &str = \"#[cfg(test)]\";\nfn real() {}\n";
        assert!(production_code(in_string).contains("fn real()"), "a marker inside a string literal");
        let in_comment = "/// The attribute #[cfg(test)] would gate it.\nfn real() {}\n";
        assert!(production_code(in_comment).contains("fn real()"), "a marker inside a comment");
        let both = "#[cfg(test)]\nmod tests {\n    const M: &str = \"#[cfg(test)]\";\n}\nfn real() {}\n";
        let code = production_code(both);
        assert!(code.contains("fn real()") && !code.contains("const M"), "the real marker still strips its item: {code}");
    }

    /// A `{` inside a string does not open the block of a brace-less test item: the item ends at its own
    /// semicolon, and the real items after it stay.
    #[test]
    fn a_semicolon_inside_a_string_does_not_end_a_brace_less_test_item() {
        let text = "#[cfg(test)]\nconst S: &str = \"a { b\";\nfn real() {}\n";
        let code = production_code(text);
        assert!(code.contains("fn real()"), "{code}");
        assert!(!code.contains("const S"), "the brace-less test item goes: {code}");
    }

    /// An attribute on a field strips the field, not the item that follows the list.
    #[test]
    fn a_cfg_test_field_strips_only_the_field() {
        let text = "struct S {\n    a: u8,\n    #[cfg(test)]\n    built: HashMap<u8, u8>,\n    b: u8,\n}\nimpl S {\n    fn kept() {}\n}\n\
                    fn lit() -> S {\n    S {\n        a: 1,\n        #[cfg(test)]\n        built: 0\n    }\n}\n\
                    #[cfg(test)]\nfn gone<A, B>(x: (u8, u8)) -> u8 {\n    0\n}\nfn kept_too() {}\n";
        let code = production_code(text);
        for kept in ["a: u8,", "b: u8,", "fn kept()", "a: 1,", "fn kept_too()"] {
            assert!(code.contains(kept), "{kept} is production code: {code}");
        }
        for gone in ["built", "fn gone"] {
            assert!(!code.contains(gone), "{gone} is test code: {code}");
        }
    }

    #[test]
    fn production_code_strips_each_item_following_cfg_test() {
        let text = "fn x() {}\n#[cfg(test)]\nfn helper() { eprintln!(\"x\"); }\nfn y() {}\n#[cfg(test)]\nmod tests {\n    fn z() { eprintln!(\"ok\"); }\n}\n";
        assert_eq!(production_code(text), "fn x() {}\n\nfn y() {}\n\n", "two markers, not just the first or the last");
    }

    /// A brace-less item (`sources/dbus/mod.rs`'s `#[cfg(test)] pub mod fake;`,
    /// pointing at a separate file) ends at its `;`: `find('{')` must not run
    /// past it into some later, unrelated item's brace, which would wrongly
    /// strip every real item in between along with it.
    #[test]
    fn production_code_ends_a_brace_less_item_at_its_semicolon() {
        let text = "#[cfg(test)]\npub mod fake;\nfn real_code() {}\nfn also_real() {}\n";
        assert_eq!(
            production_code(text),
            "\nfn real_code() {}\nfn also_real() {}\n",
            "only the `mod fake;` stripped, not the real items after it"
        );
    }

    #[test]
    fn a_brace_in_a_comment_of_a_test_item_leaves_the_production_code_alone() {
        let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    // an unmatched { in a comment\n}\nfn b() {}\n";
        let code = production_code_without_comments(text);
        assert!(code.contains("fn a()") && code.contains("fn b()"), "both production items stay: {code}");
        assert!(!code.contains("mod tests"), "the test item goes: {code}");
        // And the same of `production_code` alone, the view the word lists are given: it reads the
        // comments, but it does not count their braces, so the test item still ends where its own
        // brace closes.
        let with_comments = production_code(text);
        assert!(with_comments.contains("fn a()") && with_comments.contains("fn b()"), "both production items stay: {with_comments}");
        assert!(!with_comments.contains("mod tests"), "the test item goes: {with_comments}");
    }

    #[test]
    fn production_code_without_comments_drops_the_tests_and_the_comments_and_keeps_the_calls() {
        let text = "fn open() {\n    // self.from_a_comment() and a stray } brace\n    self.show();\n}\n\
                    #[cfg(test)]\nmod tests {\n    fn t() {\n        self.from_a_test();\n    }\n}\n";
        // The comment's brace does not end `open` either: the scans read the code's own braces.
        assert_eq!(production_code_without_comments(text), "fn open() {\n    \n    self.show();\n}\n\n");
    }

    #[test]
    fn function_body_extracts_the_brace_matched_body() {
        let text = "fn a() { 1 }\nfn b() {\n    if true { 2 } else { 3 }\n}\n";
        assert_eq!(function_body(text, "fn a("), "{ 1 }");
        assert_eq!(function_body(text, "fn b("), "{\n    if true { 2 } else { 3 }\n}");
    }

    #[test]
    fn a_placeholder_no_call_interpolates_is_never_used() {
        let code = "fn catalog(x: &str) { log(&format!(\"a {what}\")); catalog(\"{dead}\"); note(\"b\"); }";
        assert_eq!(call_texts(code, &["log(", "note("]), ["log(&format!(\"a {what}\"))", "note(\"b\")"]);
        assert_placeholders_reached(&["{what}"], code, &["log(", "note("]);
        let dead = std::panic::catch_unwind(|| assert_placeholders_reached(&["{what}", "{dead}"], code, &["log(", "note("]));
        assert!(dead.is_err(), "a placeholder only a longer name carries is not reached");
    }

    #[test]
    fn the_index_ban_sees_ranges_and_bare_indexes() {
        for bad in ["let x = &s[a..b];", "s[a..=b]", "let t = v[i];", "f(x)[0]", "f()?[0]", "m[i][j]", "&s[..n]", "&s[n..]", "w[..]"] {
            assert!(panicking_index(bad).is_some(), "{bad}");
        }
        for good in
            ["let a: [u8; 4] = [0; 4];", "#[derive(Debug)]", "let v = vec![1, 2];", "s.get(a..b)", "for i in 0..n {}", "fn f(x: &[u8]) {}"]
        {
            assert!(panicking_index(good).is_none(), "{good}");
        }
    }

    #[test]
    fn log_calls_take_the_whole_statement() {
        let text = "log(\"a\");\nlog(&format!(\n    \"b {}\",\n    pad.text().len()\n));\nother(x);";
        assert_eq!(log_calls(text), ["log(\"a\")", "log(&format!(\n    \"b {}\",\n    pad.text().len()\n))"]);
    }
}
