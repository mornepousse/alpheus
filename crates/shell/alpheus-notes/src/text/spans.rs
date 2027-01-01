//! Inline syntax highlighting spans (`code`, `#tag`, `https://…`) and code-fence detection.
//!
//! Pure, single-pass over one logical line: never panics, never slices unchecked, never logs.
//! See: docs/features/notes.md

use std::ops::Range;

/// Kind of inline highlight inside a logical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineKind {
    Code,
    Tag,
    Url,
    WikiLink,
}

/// One non-overlapping inline span in pad byte coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineSpan {
    pub range: Range<usize>,
    pub kind: InlineKind,
}

/// Whether `line` opens or closes a fenced code block (optional spaces then three backticks).
pub fn is_fence_line(line: &str) -> bool {
    line.trim_start_matches(' ').starts_with("```")
}

/// Whether the logical line starting at `line_start` sits inside (or is) a fenced code block.
pub fn in_code_fence(text: &str, line_start: usize) -> bool {
    let mut open = false;
    let mut offset = 0usize;
    for line in text.split('\n') {
        let fence = is_fence_line(line);
        if offset == line_start {
            return open || fence;
        }
        if fence {
            open = !open;
        }
        offset = offset.saturating_add(line.len()).saturating_add(1);
        if offset > line_start {
            return open;
        }
    }
    open
}

/// Scans one logical `line` (starting at byte `base` of the pad) for inline `` `code` ``, `#tag`
/// (including nested `#a/b`), and `http://`/`https://` URLs.
pub fn inline_spans(line: &str, base: usize) -> Vec<InlineSpan> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rest) = line.get(i..) {
        let Some(ch) = rest.chars().next() else { break };
        // Inline code: `...` (non-empty, closing backtick on same line).
        if ch == '`' {
            if let Some(after) = rest.get(1..)
                && let Some(close) = after.find('`')
                && close > 0
            {
                let end = i + 1 + close + 1;
                out.push(InlineSpan { range: (base + i)..(base + end), kind: InlineKind::Code });
                i = end;
                continue;
            }
            i += 1;
            continue;
        }
        // URL: http:// or https:// at a word boundary.
        if (rest.starts_with("https://") || rest.starts_with("http://")) && starts_token(line, i) {
            let raw_len = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let trimmed = trim_url_tail(rest.get(..raw_len).unwrap_or(""));
            let scheme_len = if rest.starts_with("https://") { 8 } else { 7 };
            if trimmed.len() > scheme_len {
                out.push(InlineSpan { range: (base + i)..(base + i + trimmed.len()), kind: InlineKind::Url });
                i += trimmed.len();
                continue;
            }
        }
        // Wiki link: double-bracketed note title (non-empty, single line, up to 120 bytes).
        if ch == '['
            && let Some(link_len) = scan_wiki_link(rest)
        {
            out.push(InlineSpan { range: (base + i)..(base + i + link_len), kind: InlineKind::WikiLink });
            i += link_len;
            continue;
        }
        // Inline #tag (supports nested #dev/rust; never `# heading` or `#123`).
        if ch == '#'
            && starts_token(line, i)
            && let Some(tag_len) = scan_tag(rest)
        {
            out.push(InlineSpan { range: (base + i)..(base + i + tag_len), kind: InlineKind::Tag });
            i += tag_len;
            continue;
        }
        i += ch.len_utf8();
    }
    out
}

/// Scans a double-bracketed wiki link at the start of `rest`, returning its total byte length.
fn scan_wiki_link(rest: &str) -> Option<usize> {
    let mut chars = rest.chars();
    if chars.next() != Some('[') || chars.next() != Some('[') {
        return None;
    }
    let inner = rest.get(2..)?;
    let close = inner.find(is_wiki_stop)?;
    if close == 0 || close > 120 {
        return None;
    }
    let after = inner.get(close..)?;
    let mut tail = after.chars();
    if tail.next() != Some(']') || tail.next() != Some(']') {
        return None;
    }
    let title = inner.get(..close)?.trim();
    (!title.is_empty()).then_some(2 + close + 2)
}

fn is_wiki_stop(c: char) -> bool {
    matches!(c, ']' | '[' | '\n')
}

/// Returns the wiki-link title under `col_byte` on `line`, or the lone wiki link on `line` when
/// the caret is elsewhere on that line.
pub fn wiki_link_at(line: &str, col_byte: usize) -> Option<&str> {
    let links: Vec<Range<usize>> = inline_spans(line, 0).into_iter().filter(|s| s.kind == InlineKind::WikiLink).map(|s| s.range).collect();
    let chosen =
        links.iter().find(|r| col_byte >= r.start && col_byte <= r.end).or_else(|| if links.len() == 1 { links.first() } else { None })?;
    let inner = line.get(chosen.start + 2..chosen.end.saturating_sub(2))?.trim();
    (!inner.is_empty()).then_some(inner)
}

/// Whether byte `i` starts a token (start of line, or preceded by space/opening punctuation).
fn starts_token(line: &str, i: usize) -> bool {
    match line.get(..i).and_then(|head| head.chars().next_back()) {
        None => true,
        Some(c) => c.is_whitespace() || matches!(c, '(' | '[' | '{' | '"' | '\''),
    }
}

/// Trims sentence punctuation at the end of a URL while keeping balanced parentheses.
fn trim_url_tail(mut s: &str) -> &str {
    loop {
        let Some(last) = s.chars().next_back() else { return s };
        let drop = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' => true,
            ')' => s.matches(')').count() > s.matches('(').count(),
            ']' => s.matches(']').count() > s.matches('[').count(),
            _ => false,
        };
        if !drop {
            return s;
        }
        s = s.get(..s.len().saturating_sub(last.len_utf8())).unwrap_or("");
    }
}

/// Scans `#<letter><alnum|_|-|/>*` (trailing `/` dropped), returning total byte length.
fn scan_tag(rest: &str) -> Option<usize> {
    let body = rest.get(1..)?;
    let first = body.chars().next()?;
    if !first.is_alphabetic() {
        return None;
    }
    let mut len = 1 + first.len_utf8();
    for (idx, c) in body.get(first.len_utf8()..)?.char_indices() {
        if c.is_alphanumeric() || matches!(c, '_' | '-' | '/') {
            len = 1 + first.len_utf8() + idx + c.len_utf8();
        } else {
            break;
        }
    }
    while rest.get(..len).is_some_and(|s| s.ends_with('/')) {
        len = len.saturating_sub(1);
    }
    (len > 1).then_some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_code_tags_and_urls_without_false_positives() {
        let line = "see `cargo test` for #dev/rust and (https://example.org/a(b)). # heading #123";
        let spans = inline_spans(line, 10);
        let parts: Vec<(&str, InlineKind)> =
            spans.iter().map(|s| (line.get(s.range.start - 10..s.range.end - 10).unwrap(), s.kind)).collect();
        assert_eq!(
            parts,
            vec![("`cargo test`", InlineKind::Code), ("#dev/rust", InlineKind::Tag), ("https://example.org/a(b)", InlineKind::Url),]
        );
    }

    #[test]
    fn url_fragment_is_not_split_as_tag() {
        let line = "https://example.org/doc#section";
        let spans = inline_spans(line, 0);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].kind, InlineKind::Url);
        assert_eq!(line.get(spans[0].range.clone()), Some(line));
    }

    #[test]
    fn code_fence_parity_tracks_fenced_blocks() {
        let text = "plain\n```rust\nlet x = 1;\n```\nafter";
        assert!(!in_code_fence(text, 0));
        assert!(in_code_fence(text, 6));
        assert!(in_code_fence(text, 14));
        assert!(in_code_fence(text, 25));
        assert!(!in_code_fence(text, 29));
    }

    #[test]
    fn wiki_link_spans_and_lookup() {
        let line = "see [[Ideas]] and [[Sprint Plan]]";
        let spans = inline_spans(line, 0);
        let links: Vec<&str> =
            spans.iter().filter(|s| s.kind == InlineKind::WikiLink).map(|s| line.get(s.range.clone()).unwrap()).collect();
        assert_eq!(links, vec!["[[Ideas]]", "[[Sprint Plan]]"]);
        assert_eq!(wiki_link_at(line, 6), Some("Ideas"));
        assert_eq!(wiki_link_at(line, 22), Some("Sprint Plan"));
        assert_eq!(wiki_link_at(line, 0), None, "ambiguous line outside both links");
        assert_eq!(wiki_link_at("jump to [[Solo Note]] please", 0), Some("Solo Note"), "lone link on line");
        assert_eq!(wiki_link_at("empty [[]] ignored", 8), None);
    }
}
