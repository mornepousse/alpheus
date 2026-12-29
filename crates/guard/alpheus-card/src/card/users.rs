//! The row of the users who may answer, scrolled so the chosen one stays whole.

use unicode_width::UnicodeWidthStr;

use super::span::{Span, span};
use super::text::{char_width, fit};
use super::tone::Tone;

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

impl Strip {
    /// The columns shown in `inner`: `lo..hi`, and whether an ellipsis marks what is cut on the
    /// left and on the right. The chosen name stays in view.
    fn window(&self, inner: usize) -> (usize, usize, bool, bool) {
        let (total, from, to) = (self.total, self.from, self.to);
        if total <= inner {
            return (0, total, false, false);
        }
        let mut start = usize::midpoint(from, to).saturating_sub(inner / 2).min(total - inner);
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

/// The users, one space apart. When they do not fit, the row scrolls so the chosen one is whole
/// and a `…` marks each cut side; a chosen name too wide for the row is itself cut.
pub(super) fn users_row(users: &[String], chosen: usize, inner: usize) -> Vec<Span> {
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
