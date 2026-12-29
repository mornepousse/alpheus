//! What every rule shares: the comments of a Rust file, the links and headings of a Markdown one,
//! and the repository's files.

use std::path::{Path, PathBuf};

/// The repository's root, with no `..` left in it (a path under it can be stripped of it).
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().expect("the repository's root")
}

/// Every crate's folder under `crates`, directly or in a group folder.
pub fn crate_dirs(crates: &Path) -> Vec<PathBuf> {
    let below = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
    };
    let is_crate = |p: &PathBuf| ["Cargo.toml", "src", "tests"].iter().any(|n| p.join(n).exists());
    let mut out: Vec<PathBuf> = below(crates)
        .into_iter()
        .flat_map(|p| if is_crate(&p) { vec![p] } else { below(&p).into_iter().filter(is_crate).collect() })
        .collect();
    out.sort();
    out
}

/// Every file below `dir` with the extension `ext`, sorted.
pub fn files_with(dir: &Path, ext: &str) -> Vec<PathBuf> {
    fn walk(d: &Path, ext: &str, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(d) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, ext, out);
            } else if p.extension().is_some_and(|x| x == ext) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, ext, &mut out);
    out.sort();
    out
}

/// The comments of a Rust source, one `(line, text)` per line, markers (`//`, `///`, `//!`, `/*`)
/// included. Read from the daemon's lexer: what `without_comments` removes is what this returns,
/// so a `//` inside a string or a raw string is never a comment.
///
/// The comment is found where the stripped text stops following the original: that char is the `/`
/// that opens it. A `//` or `/*` that the stripped text does not hold at that point also opens one,
/// so a comment right before a char equal to its own start (`/* c *//x`) is found. The extent is
/// read from its own kind (a line comment ends before the newline, a block comment at its matching
/// `*/`; the newlines inside one stay in the stripped text, as in the lexer). Limit: two block
/// comments touching, with the second's start equal to what follows the first, read as one.
pub fn comments(text: &str) -> Vec<(usize, String)> {
    let t: Vec<char> = text.chars().collect();
    let kept: Vec<char> = super::code::without_comments(text).chars().collect();
    let (mut i, mut j, mut line) = (0, 0, 1);
    let mut out = Vec::new();
    while i < t.len() {
        let opens = t[i] == '/' && matches!(t.get(i + 1), Some('/' | '*')) && kept.get(j..j + 2) != Some(&t[i..i + 2]);
        if !opens && kept.get(j) == Some(&t[i]) {
            if t[i] == '\n' {
                line += 1;
            }
            i += 1;
            j += 1;
            continue;
        }
        let end = if t.get(i + 1) == Some(&'/') {
            t[i..].iter().position(|&c| c == '\n').map_or(t.len(), |p| i + p)
        } else {
            let (mut depth, mut k) = (0, i);
            while k < t.len() {
                match (t[k], t.get(k + 1)) {
                    ('/', Some('*')) => {
                        depth += 1;
                        k += 2;
                    }
                    ('*', Some('/')) => {
                        depth -= 1;
                        k += 2;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => k += 1,
                }
            }
            k.min(t.len())
        };
        let body: String = t[i..end].iter().collect();
        for (n, piece) in body.split('\n').enumerate() {
            out.push((line + n, piece.to_string()));
        }
        let newlines = body.matches('\n').count();
        line += newlines;
        j += newlines;
        i = end;
    }
    out
}

/// The target of every inline Markdown link or image (`[text](target)`), with its line. Fenced
/// code blocks and inline code spans hold no link.
pub fn markdown_links(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (n, line) in prose_lines(text) {
        let line = without_code_spans(line);
        let mut rest = line.as_str();
        while let Some(p) = rest.find("](") {
            let after = &rest[p + 2..];
            let mut depth = 0;
            let close = after.char_indices().find_map(|(k, c)| match c {
                '(' => {
                    depth += 1;
                    None
                }
                ')' if depth == 0 => Some(k),
                ')' => {
                    depth -= 1;
                    None
                }
                _ => None,
            });
            let Some(close) = close else { break };
            let target = after[..close].split_whitespace().next().unwrap_or("").trim_matches(['<', '>']);
            if !target.is_empty() {
                out.push((n, target.to_string()));
            }
            rest = &after[close..];
        }
    }
    out
}

/// The lines of a Markdown document outside its fenced code blocks, numbered from 1.
fn prose_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut fenced = false;
    text.lines().enumerate().filter_map(move |(n, line)| {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            return None;
        }
        (!fenced).then_some((n + 1, line))
    })
}

/// A line with the inside of its inline code spans (backticks included) turned into spaces.
fn without_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
            out.push(' ');
        } else {
            out.push(if in_code { ' ' } else { c });
        }
    }
    out
}

/// GitHub's anchor of a heading: lowercase; everything but letters, digits, spaces, `-` and `_`
/// dropped; spaces to `-`. A repeated title gets `-1`, `-2`: that is `anchors`' job, not this one's.
pub fn slug(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The anchors a Markdown document offers, in order, repeats numbered, headings inside fenced
/// code blocks left out.
pub fn anchors(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut taken: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    for (_, line) in prose_lines(text) {
        let hashes = line.chars().take_while(|&c| c == '#').count();
        let Some(title) = line.get(hashes..).and_then(|r| r.strip_prefix(' ')).filter(|_| (1..=6).contains(&hashes)) else { continue };
        let base = slug(&link_texts(title.trim().trim_end_matches('#').trim_end()));
        // github-slugger: a taken slug is retried with the next number of its own base.
        let mut slug = base.clone();
        while taken.contains_key(&slug) {
            let n = taken.entry(base.clone()).or_insert(0);
            *n += 1;
            slug = format!("{base}-{n}");
        }
        taken.insert(slug.clone(), 0);
        out.push(slug);
    }
    out
}

/// A heading with each `[text](target)` reduced to `text`.
fn link_texts(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(open) = rest.find('[') {
        let Some(mid) = rest[open..].find("](").map(|p| open + p) else { break };
        let Some(close) = rest[mid..].find(')').map(|p| mid + p) else { break };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..mid]);
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_skip_strings_and_raw_strings() {
        let src = "let a = \"// not a comment\"; // a comment\nlet b = r#\"/* nor this */ // nor this\"#;\nlet url = \"http://x\";\n";
        assert_eq!(comments(src), vec![(1, "// a comment".to_string())]);
    }

    #[test]
    fn comments_carry_their_line_and_every_kind() {
        let src = "/// doc\nfn f() {\n    // inner\n    let x = 1; /* block\n       two */ let y = 2;\n}\n//! tail\n";
        assert_eq!(
            comments(src),
            vec![
                (1, "/// doc".to_string()),
                (3, "// inner".to_string()),
                (4, "/* block".to_string()),
                (5, "       two */".to_string()),
                (7, "//! tail".to_string()),
            ]
        );
    }

    #[test]
    fn a_block_comment_followed_by_a_slash_is_one_comment() {
        assert_eq!(comments("let a = 1; /* c *//x\nlet b = 2; // d\n"), vec![(1, "/* c */".to_string()), (2, "// d".to_string())]);
    }

    #[test]
    fn a_block_comment_followed_by_the_same_char_is_still_a_comment() {
        assert_eq!(comments("/* x */x\n"), vec![(1, "/* x */".to_string())]);
    }

    #[test]
    fn slug_follows_github() {
        assert_eq!(slug("The `dnd` file & you"), "the-dnd-file--you");
        assert_eq!(slug("Café: l'été (2)"), "café-lété-2");
        assert_eq!(slug("snake_case and-dash"), "snake_case-and-dash");
    }

    #[test]
    fn only_exact_repeats_are_numbered() {
        assert_eq!(anchors("# Foo 2\n# Foo\n# Foo\n# Foo-1\n"), ["foo-2", "foo", "foo-1", "foo-1-1"]);
    }

    #[test]
    fn a_repeated_heading_gets_a_number() {
        let doc = "# Same\n## Same\n### Same\n```\n# not a heading\n```\n## Other\n";
        assert_eq!(anchors(doc), ["same", "same-1", "same-2", "other"]);
    }

    #[test]
    fn a_link_in_a_heading_is_its_text_only() {
        assert_eq!(anchors("## See [the page](x.md) now\n"), ["see-the-page-now"]);
    }

    #[test]
    fn links_skip_code() {
        let doc = "See [a](docs/a.md) and `[b](no.md)`.\n```\n[c](no.md)\n```\n![img](i.png) [d](e.md#frag \"title\")\n";
        assert_eq!(markdown_links(doc), vec![(1, "docs/a.md".to_string()), (5, "i.png".to_string()), (5, "e.md#frag".to_string())]);
    }
}
