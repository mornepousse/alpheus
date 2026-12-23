//! The workspace's Rust sources read as text: comments and literals masked, `#[test]` functions
//! found, production code told from test code. Every check of the judge reads through here.

use std::path::{Path, PathBuf};

/// The workspace's top folder.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("workspace root")
}

/// This crate's folder, where the recorded files live.
pub fn arch() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The workspace members of the root `Cargo.toml`, as (package name, folder), the judge left out.
pub fn members(root: &Path) -> Vec<(String, PathBuf)> {
    let manifest: toml::Table = read(&root.join("Cargo.toml")).parse().expect("root Cargo.toml");
    let members = manifest["workspace"]["members"].as_array().expect("members");
    let mut out: Vec<(String, PathBuf)> = members
        .iter()
        .filter_map(|m| m.as_str())
        .map(|m| root.join(m))
        .map(|dir| (package_name(&dir), dir))
        .filter(|(name, _)| name != "alpheus-arch")
        .collect();
    out.sort();
    out
}

fn package_name(dir: &Path) -> String {
    let manifest: toml::Table = read(&dir.join("Cargo.toml")).parse().expect("member Cargo.toml");
    manifest["package"]["name"].as_str().expect("package name").to_string()
}

/// Every `.rs` file under `dir`, sorted, `target` and hidden folders skipped.
pub fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() && name != "target" && !name.starts_with('.') {
                stack.push(p);
            } else if name.ends_with(".rs") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// A file that is test code by its place: under a `tests/` folder, a `tests.rs`, a `*_tests.rs`,
/// or a `testing` module.
pub fn is_test_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    rel.split('/').any(|c| c == "tests" || c == "testing") || name == "tests.rs" || name == "testing.rs" || name.ends_with("_tests.rs")
}

/// A source with two views of the same length: `code` has comments and the contents of literals
/// blanked, `text` has comments blanked only. Newlines are kept, so offsets and lines agree.
pub struct Masked {
    pub code: String,
    pub text: String,
}

enum Token {
    Plain,
    Comment,
    /// A literal: the bytes of its opening and closing delimiters.
    Literal(usize, usize),
}

pub fn mask(src: &str) -> Masked {
    let b = src.as_bytes();
    let (mut code, mut text) = (b.to_vec(), b.to_vec());
    let mut i = 0;
    while i < b.len() {
        let (end, token) = token_at(b, i);
        match token {
            Token::Comment => {
                blank(&mut code, i, end);
                blank(&mut text, i, end);
            }
            Token::Literal(open, close) => blank(&mut code, i + open, end - close),
            Token::Plain => {}
        }
        i = end.max(i + 1);
    }
    let string = |v: Vec<u8>| String::from_utf8(v).expect("blanking keeps UTF-8");
    Masked { code: string(code), text: string(text) }
}

fn blank(v: &mut [u8], from: usize, to: usize) {
    for c in &mut v[from..to] {
        if *c != b'\n' {
            *c = b' ';
        }
    }
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn token_at(b: &[u8], i: usize) -> (usize, Token) {
    let at = |k: usize| b.get(k).copied().unwrap_or(0);
    let after_ident = i > 0 && is_ident(b[i - 1]);
    match (at(i), at(i + 1)) {
        (b'/', b'/') => (line_end(b, i), Token::Comment),
        (b'/', b'*') => (block_end(b, i), Token::Comment),
        (b'"', _) => (string_end(b, i + 1), Token::Literal(1, 1)),
        (b'b', b'"') if !after_ident => (string_end(b, i + 2), Token::Literal(2, 1)),
        (b'b', b'\'') if !after_ident => char_at(b, i + 1).map_or((i + 1, Token::Plain), |e| (e, Token::Literal(2, 1))),
        (b'r', b'"' | b'#') if !after_ident => raw_at(b, i, 1),
        (b'b', b'r') if !after_ident && matches!(at(i + 2), b'"' | b'#') => raw_at(b, i, 2),
        (b'\'', _) => char_at(b, i).map_or((i + 1, Token::Plain), |e| (e, Token::Literal(1, 1))),
        _ => (i + 1, Token::Plain),
    }
}

fn line_end(b: &[u8], i: usize) -> usize {
    b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |p| i + p)
}

fn block_end(b: &[u8], i: usize) -> usize {
    let (mut depth, mut k) = (0usize, i);
    while k + 1 < b.len() {
        match (b[k], b[k + 1]) {
            (b'/', b'*') => (depth, k) = (depth + 1, k + 2),
            (b'*', b'/') if depth == 1 => return k + 2,
            (b'*', b'/') => (depth, k) = (depth - 1, k + 2),
            _ => k += 1,
        }
    }
    b.len()
}

/// The end (past the closing quote) of a string whose contents start at `k`.
fn string_end(b: &[u8], mut k: usize) -> usize {
    while k < b.len() {
        match b[k] {
            b'\\' => k += 2,
            b'"' => return k + 1,
            _ => k += 1,
        }
    }
    b.len()
}

/// A raw string at `i` with a prefix of `prefix` bytes (`r` or `br`), or a plain `r` identifier.
fn raw_at(b: &[u8], i: usize, prefix: usize) -> (usize, Token) {
    let hashes = b[i + prefix..].iter().take_while(|&&c| c == b'#').count();
    let quote = i + prefix + hashes;
    if b.get(quote) != Some(&b'"') {
        return (i + 1, Token::Plain);
    }
    let mut k = quote + 1;
    while k < b.len() {
        if b[k] == b'"' && b[k + 1..].iter().take(hashes).filter(|&&c| c == b'#').count() == hashes {
            return (k + 1 + hashes, Token::Literal(prefix + hashes + 1, hashes + 1));
        }
        k += 1;
    }
    (b.len(), Token::Literal(prefix + hashes + 1, 0))
}

/// The end of a character literal at `i` (its opening quote), or None for a lifetime.
fn char_at(b: &[u8], i: usize) -> Option<usize> {
    let next = *b.get(i + 1)?;
    if next == b'\\' {
        let close = b[i + 3..].iter().position(|&c| c == b'\'')?;
        return Some(i + 3 + close + 1);
    }
    let width = match next {
        0..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    };
    (b.get(i + 1 + width) == Some(&b'\'')).then_some(i + 2 + width)
}

/// The offset of the brace that closes the one at `open`, in a masked `code` view.
pub fn closing_brace(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (k, c) in code.bytes().enumerate().skip(open) {
        match c {
            b'{' => depth += 1,
            b'}' if depth == 1 => return Some(k),
            b'}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// One `#[test]` function: its name, whether it is `#[ignore]`d, and its normalised text (its
/// attributes and body, comments and every whitespace removed).
#[derive(Debug, Clone)]
pub struct TestFn {
    pub name: String,
    pub ignored: bool,
    pub body: String,
}

/// Every `#[test]` function of a source, inline or not; a `#[test]` in a comment or a string is not one.
pub fn tests_in(src: &str) -> Vec<TestFn> {
    let m = mask(src);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = m.code[from..].find("#[test]") {
        let at = from + p;
        from = at + "#[test]".len();
        if let Some(t) = test_at(&m, at) {
            out.push(t);
        }
    }
    out
}

fn test_at(m: &Masked, at: usize) -> Option<TestFn> {
    let start = attributes_before(&m.code, at);
    let fn_at = at + find_word(&m.code[at..], "fn")?;
    let name: String = m.code[fn_at + 2..].trim_start().chars().take_while(|&c| c.is_alphanumeric() || c == '_').collect();
    let open = fn_at + m.code[fn_at..].find('{')?;
    if name.is_empty() || m.code[fn_at..open].contains(';') {
        return None;
    }
    let close = closing_brace(&m.code, open)?;
    let ignored = m.code[start..fn_at].contains("#[ignore");
    Some(TestFn { name, ignored, body: normalise(&m.text[start..=close]) })
}

/// The start of the run of attributes that ends with the one at `at`.
pub fn attributes_before(code: &str, at: usize) -> usize {
    let mut start = at;
    loop {
        let before = code[..start].trim_end();
        if !before.ends_with(']') {
            return start;
        }
        let mut depth = 0usize;
        let Some(open) = before.bytes().enumerate().rev().find_map(|(k, c)| {
            match c {
                b']' => depth += 1,
                b'[' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(k)
        }) else {
            return start;
        };
        if open == 0 || &before[open - 1..open] != "#" {
            return start;
        }
        start = open - 1;
    }
}

/// The offset of `word` standing alone (not inside a longer identifier).
pub fn find_word(hay: &str, word: &str) -> Option<usize> {
    let b = hay.as_bytes();
    let mut from = 0;
    while let Some(p) = hay[from..].find(word) {
        let at = from + p;
        let end = at + word.len();
        let alone = (at == 0 || !is_ident(b[at - 1])) && b.get(end).is_none_or(|&c| !is_ident(c));
        if alone {
            return Some(at);
        }
        from = end;
    }
    None
}

pub fn normalise(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// FNV-1a, 64 bits: a stable hash that needs no dependency (std's `DefaultHasher` may change).
pub fn hash(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The source with every item under a `#[cfg(...)]` that names `test` blanked in both views: what
/// is left is production code.
pub fn production(src: &str) -> Masked {
    let mut m = mask(src);
    let mut from = 0;
    while let Some(p) = m.code[from..].find("#[cfg(") {
        let at = from + p;
        let close = at + m.code[at..].find(']').unwrap_or(0);
        from = close.max(at + 1);
        if find_word(&m.code[at..close], "test").is_none() {
            continue;
        }
        let rest = &m.code[close..];
        let end = match (rest.find('{'), rest.find(';')) {
            (Some(o), Some(s)) if s < o => close + s,
            (Some(o), _) => closing_brace(&m.code, close + o).unwrap_or(m.code.len() - 1),
            (None, Some(s)) => close + s,
            (None, None) => m.code.len() - 1,
        };
        let (mut code, mut text) = (std::mem::take(&mut m.code).into_bytes(), std::mem::take(&mut m.text).into_bytes());
        blank(&mut code, at, end + 1);
        blank(&mut text, at, end + 1);
        m = Masked { code: String::from_utf8(code).unwrap(), text: String::from_utf8(text).unwrap() };
        from = end + 1;
    }
    m
}

/// The string literals of a source, each with the offset of its opening quote in the masked views.
/// Only plain `"..."` literals: what the log words and the frozen lines are written with.
pub fn literal_at(m: &Masked, quote: usize) -> Option<String> {
    let close = quote + 1 + m.code[quote + 1..].find('"')?;
    let raw = &m.text[quote + 1..close];
    let mut out = String::new();
    let mut lines = raw.split('\n');
    out.push_str(lines.next().unwrap_or(""));
    for line in lines {
        match out.strip_suffix('\\') {
            Some(kept) => out = format!("{kept}{}", line.trim_start()),
            None => out = format!("{out}\\n{line}"),
        }
    }
    Some(out)
}

#[test]
fn masking_hides_comments_strings_and_chars_but_not_lifetimes() {
    let src = "fn a<'x>(s: &'x str) { let c = '{'; let d = \"#[test] }\"; /* } */ // }\n let r = r#\"}\"#; }";
    let m = mask(src);
    assert_eq!(m.code.len(), src.len());
    assert_eq!(closing_brace(&m.code, src.find('{').unwrap()), Some(src.len() - 1));
    assert!(!m.code.contains("#[test]") && m.text.contains("#[test]"));
    assert!(m.code.contains("'x"), "a lifetime is code");
}

#[test]
fn tests_are_found_with_their_attributes_and_nothing_else() {
    let src = "/// doc\n#[test]\n#[ignore = \"heavy\"]\nfn a() { x(); }\n// #[test]\n// fn b() {}\nconst S: &str = \"#[test] fn c() {}\";\n#[test]\nfn d() {}\n";
    let found = tests_in(src);
    let names: Vec<&str> = found.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["a", "d"]);
    assert!(found[0].ignored && !found[1].ignored);
    assert_eq!(found[0].body, "#[test]#[ignore=\"heavy\"]fna(){x();}");
}

#[test]
fn test_configured_items_are_not_production() {
    let src =
        "fn p() { log(\"kept\"); }\n#[cfg(test)]\nmod tests { fn t() { log(\"gone\"); } }\n#[cfg(not(feature = \"testing\"))]\nfn q() {}\n";
    let m = production(src);
    assert!(m.text.contains("kept") && !m.text.contains("gone"));
    assert!(m.text.contains("fn q"), "a cfg that only names a feature called testing is production");
}
