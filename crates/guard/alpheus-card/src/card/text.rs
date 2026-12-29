//! The card's text cut to its columns: fitted, wrapped by display width, a label without its marks.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The most of a message the card reads, bytes: three rows of 48 columns need far less, and a
/// caller's megabyte description must not be cleaned and wrapped again on every key.
pub const MESSAGE_MAX_BYTES: usize = 4096;

pub(super) fn char_width(c: char) -> usize {
    c.width().unwrap_or(0)
}

/// `text` cut to `width` columns, with `…` when something was dropped.
pub(super) fn fit(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        if used + char_width(c) + 1 > width {
            break;
        }
        used += char_width(c);
        out.push(c);
    }
    out.push('…');
    out
}

/// `text` cut to its last `width` columns.
pub(super) fn tail(text: &str, width: usize) -> &str {
    let mut used = 0;
    for (i, c) in text.char_indices().rev() {
        used += char_width(c);
        if used > width {
            return &text[i + c.len_utf8()..];
        }
    }
    text
}

/// `text` cut to its first `width` columns.
fn head(text: &str, width: usize) -> &str {
    let mut used = 0;
    for (i, c) in text.char_indices() {
        used += char_width(c);
        if used > width {
            return &text[..i];
        }
    }
    text
}

/// Wraps by display width: breaks at spaces, else inside a word; at most `rows` rows (at least
/// one), the last ending in `…` when text was cut. Only the first `MESSAGE_MAX_BYTES` are read.
pub fn wrap(text: &str, width: usize, rows: usize) -> Vec<String> {
    let rows = rows.max(1);
    let capped = text.len() > MESSAGE_MAX_BYTES;
    let text = if capped { &text[..text.floor_char_boundary(MESSAGE_MAX_BYTES)] } else { text };
    let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0;
    for word in clean.split_whitespace() {
        let ww = word.width();
        if !cur.is_empty() {
            if cur_w + 1 + ww <= width {
                cur.push(' ');
                cur.push_str(word);
                cur_w += 1 + ww;
                continue;
            }
            lines.push(std::mem::take(&mut cur));
            cur_w = 0;
        }
        for c in word.chars() {
            let w = char_width(c);
            if cur_w + w > width && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur_w = 0;
            }
            cur.push(c);
            cur_w += w;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    if lines.len() > rows || capped {
        lines.truncate(rows);
        if let Some(last) = lines.last_mut() {
            // Room for the ellipsis: cut the row to `width - 1` and drop a trailing space.
            let mut cut = head(last, width.saturating_sub(1)).trim_end().to_string();
            cut.push('…');
            *last = cut;
        }
    }
    lines
}

/// `text` cut into rows of at most `width` columns, nothing dropped and no `…`: a character that
/// does not fit starts the next row, and a lone one wider than `width` takes a row alone. Every row
/// is allocated at the text's length, so none regrows: a regrowth would leave an unwiped fragment
/// of a password behind.
pub(super) fn hard_wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::with_capacity(text.len())];
    let mut used = 0;
    for c in text.chars().filter(|c| !c.is_control()) {
        let w = char_width(c);
        let row = lines.last_mut().expect("one row at least");
        if used + w > width && !row.is_empty() {
            lines.push(String::with_capacity(text.len()));
            used = 0;
        }
        lines.last_mut().expect("one row at least").push(c);
        used += w;
    }
    lines
}

/// A button label without its mnemonic marks: `_` goes, `__` is one `_`.
pub fn plain(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if chars.peek() == Some(&'_') {
            out.push('_');
            chars.next();
        }
    }
    out
}
