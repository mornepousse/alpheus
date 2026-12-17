//! What the prompt's card says, row by row, as spans of text with a tone. No drawing here.
//!
//! Never:
//! - copy the password into a `String`: the field row builds its dots from the count, and shows
//!   text only when the helper asked for visible echo;
//! - let a row run past the card: everything is cut by display width, not by `char` count.
//!
//! See: docs/features/polkit.md and docs/features/keyring-prompt.md.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::field::{FieldView, Notice, Shown};
use crate::picture::Picture;

pub const COLUMNS: u16 = 48;
pub const MESSAGE_ROWS: usize = 3;
/// The most of a message the card reads, bytes: three rows of 48 columns need far less, and a
/// caller's megabyte description must not be cleaned and wrapped again on every key.
pub const MESSAGE_MAX_BYTES: usize = 4096;
pub const FAILED: &str = "Authentication failed";
pub const UNAVAILABLE: &str = "Authentication unavailable";
pub const CURSOR: char = '▏';
/// Columns the field keeps for what is typed and the cursor, however long the PAM prompt.
const MIN_FIELD: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Title,
    Text,
    Dim,
    Error,
    Selected,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub tone: Tone,
}

/// What sits under the notice: a password field, nothing (a confirmation card), or a picture and
/// the labelled lines beside it (the Wi-Fi QR code).
pub enum Body<'a> {
    Field(FieldView<'a>),
    Confirm,
    Picture(PictureView<'a>),
}

/// A picture card's body: the picture, none for a refusal, and the (label, value) lines under it.
/// The values are owned by the driver (a `&str` slice cannot be lent out of a driver that builds
/// them), which wipes what it holds.
pub struct PictureView<'a> {
    pub picture: Option<&'a Picture>,
    pub pairs: &'a [(&'static str, String)],
}

pub struct View<'a> {
    pub title: &'a str,
    pub message: &'a str,
    /// Who may answer; an empty slice drops the row.
    pub users: &'a [String],
    pub chosen: usize,
    pub notice: Option<&'a Notice>,
    pub body: Body<'a>,
    pub keys: &'a str,
}

fn span(text: impl Into<String>, tone: Tone) -> Span {
    Span { text: text.into(), tone }
}

fn char_width(c: char) -> usize {
    c.width().unwrap_or(0)
}

/// `text` cut to `width` columns, with `…` when something was dropped.
fn fit(text: &str, width: usize) -> String {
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
fn tail(text: &str, width: usize) -> &str {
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

/// The users, one space apart. When they do not fit, the row scrolls so the chosen one is whole
/// and a `…` marks each cut side; a chosen name too wide for the row is itself cut.
fn users_row(users: &[String], chosen: usize, inner: usize) -> Vec<Span> {
    if let [only] = users {
        return vec![span(fit(only, inner), Tone::Text)];
    }
    let strip = match lay_out(users, chosen, inner) {
        Ok(strip) => strip,
        Err(row) => return row,
    };
    let (lo, hi, left, right) = strip.window(inner);
    let mut row: Vec<Span> = Vec::new();
    if left {
        row.push(span("…", Tone::Dim));
    }
    let mut last_token = usize::MAX;
    for &(c, token, at) in &strip.cells {
        if at >= lo && at + char_width(c) <= hi {
            if token == last_token {
                if let Some(s) = row.last_mut() {
                    s.text.push(c);
                }
            } else {
                row.push(span(c, strip.tones[token]));
                last_token = token;
            }
        }
    }
    if right {
        row.push(span("…", Tone::Dim));
    }
    row
}

/// The user names on one line, laid out cell by cell.
struct Strip {
    /// One cell per char: (char, token, starting column); tokens are the names and the spaces.
    cells: Vec<(char, usize, usize)>,
    tones: Vec<Tone>,
    /// The columns the whole line takes, and where the chosen name starts and ends.
    total: usize,
    from: usize,
    to: usize,
}

/// The line of `users` with the chosen name in brackets; `Err` is the row to show when that name
/// alone does not fit in `inner`.
fn lay_out(users: &[String], chosen: usize, inner: usize) -> Result<Strip, Vec<Span>> {
    let mut cells: Vec<(char, usize, usize)> = Vec::new();
    let mut tones: Vec<Tone> = Vec::new();
    let mut col = 0;
    let (mut from, mut to) = (0, 0);
    for (i, name) in users.iter().enumerate() {
        if i > 0 {
            cells.push((' ', tones.len(), col));
            tones.push(Tone::Dim);
            col += 1;
        }
        let (shown, tone) = if i == chosen { (format!("[{name}]"), Tone::Selected) } else { (name.clone(), Tone::Dim) };
        if i == chosen {
            from = col;
            if shown.width() + 2 > inner {
                return Err(vec![span(fit(&shown, inner), Tone::Selected)]);
            }
        }
        for c in shown.chars() {
            cells.push((c, tones.len(), col));
            col += char_width(c);
        }
        tones.push(tone);
        if i == chosen {
            to = col;
        }
    }
    Ok(Strip { cells, tones, total: col, from, to })
}

impl Strip {
    /// The columns shown in `inner`: `lo..hi`, and whether an ellipsis marks what is cut on the
    /// left and on the right. The chosen name stays in view.
    fn window(&self, inner: usize) -> (usize, usize, bool, bool) {
        let (total, from, to) = (self.total, self.from, self.to);
        if total <= inner {
            return (0, total, false, false);
        }
        let mut start = ((from + to) / 2).saturating_sub(inner / 2).min(total - inner);
        if start > 0 && from < start + 1 {
            start = from - 1;
        }
        if start + inner < total && to > start + inner - 1 {
            start = to + 1 - inner;
        }
        let left = start > 0;
        let right = start + inner < total;
        (start + usize::from(left), start + inner - usize::from(right), left, right)
    }
}

fn field_row(field: &FieldView, inner: usize) -> Vec<Span> {
    let avail = inner.saturating_sub(char_width(CURSOR));
    // A long PAM prompt is cut so the field keeps at least `MIN_FIELD` columns, cursor included.
    let prompt = fit(field.prompt, inner.saturating_sub(MIN_FIELD));
    let prompt = prompt.as_str();
    let room = avail - prompt.width();
    let mut row = Vec::new();
    if !prompt.is_empty() {
        row.push(span(prompt, Tone::Dim));
    }
    let shown = match field.shown {
        Shown::Dots(n) => "•".repeat(n.min(room)),
        Shown::Text(t) => tail(t, room).to_string(),
    };
    row.push(span(shown, Tone::Text));
    row.push(span(CURSOR, Tone::Text));
    row
}

/// `text` cut into rows of at most `width` columns, nothing dropped and no `…`: a character that
/// does not fit starts the next row, and a lone one wider than `width` takes a row alone. Every row
/// is allocated at the text's length, so none regrows: a regrowth would leave an unwiped fragment
/// of a password behind.
fn hard_wrap(text: &str, width: usize) -> Vec<String> {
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

/// A picture card's rows: title, the pairs (labels padded to the widest + 2, values wrapped under
/// their own column), the message when there is one, keys.
fn picture_rows(view: &View, pictured: &PictureView, inner: usize) -> Vec<Vec<Span>> {
    let mut out = vec![vec![span(fit(view.title, inner), Tone::Title)]];
    let label = pictured.pairs.iter().map(|(l, _)| l.width()).max().unwrap_or(0) + 2;
    for (name, value) in pictured.pairs {
        for (i, line) in hard_wrap(value, inner.saturating_sub(label)).into_iter().enumerate() {
            let head = if i == 0 { format!("{name}{}", " ".repeat(label - name.width())) } else { " ".repeat(label) };
            out.push(vec![span(head, Tone::Dim), span(line, Tone::Text)]);
        }
    }
    if !view.message.is_empty() {
        for line in wrap(view.message, inner, MESSAGE_ROWS) {
            out.push(vec![span(line, Tone::Text)]);
        }
    }
    out.push(vec![span(fit(view.keys, inner), Tone::Dim)]);
    out
}

/// The row a picture is drawn under (`0`, the title), when the body holds one.
pub fn picture_after(view: &View) -> Option<usize> {
    matches!(&view.body, Body::Picture(PictureView { picture: Some(_), .. })).then_some(0)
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

/// Zeroes the text of every span: the rows of a card that showed a password are not left on the heap.
pub fn wipe_rows(rows: &mut [Vec<Span>]) {
    for s in rows.iter_mut().flatten() {
        // SAFETY: zero bytes are valid UTF-8, so the String stays well formed.
        crate::secret::wipe_bytes(unsafe { s.text.as_bytes_mut() });
    }
}

/// The card's rows, top to bottom: title, message, users (none when there are none), notice (blank
/// when none), field (none on a confirmation), keys. A picture card has its own order
/// (`picture_rows`).
pub fn rows(view: &View, columns: u16) -> Vec<Vec<Span>> {
    let inner = usize::from(columns.saturating_sub(2));
    if let Body::Picture(pictured) = &view.body {
        return picture_rows(view, pictured, inner);
    }
    let mut out = vec![vec![span(fit(view.title, inner), Tone::Title)]];
    for line in wrap(view.message, inner, MESSAGE_ROWS) {
        out.push(vec![span(line, Tone::Text)]);
    }
    if !view.users.is_empty() {
        out.push(users_row(view.users, view.chosen, inner));
    }
    out.push(match view.notice {
        Some(Notice::Info(t)) => vec![span(fit(t, inner), Tone::Dim)],
        Some(Notice::Error(t)) => vec![span(fit(t, inner), Tone::Error)],
        None => vec![span("", Tone::Dim)],
    });
    if let Body::Field(field) = &view.body {
        out.push(field_row(field, inner));
    }
    out.push(vec![span(fit(view.keys, inner), Tone::Dim)]);
    out
}

#[cfg(test)]
mod tests;
