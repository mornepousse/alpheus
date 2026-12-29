//! What the prompt's card says, row by row, as spans of text with a tone. No drawing here.
//!
//! Never:
//! - copy the password into a `String`: the field row builds its dots from the count, and shows
//!   text only when the helper asked for visible echo;
//! - let a row run past the card: everything is cut by display width, not by `char` count.
//!
//! See: docs/features/polkit.md and docs/features/keyring-prompt.md.

use unicode_width::UnicodeWidthStr;

use super::body::Body;
use super::picture::picture_view::picture_rows;
use super::span::{Span, span};
use super::text::{char_width, fit, tail, wrap};
use super::tone::Tone;
use super::users::users_row;
use crate::input::field::field_view::FieldView;
use crate::input::field::notice::Notice;
use crate::input::field::shown::Shown;

pub const COLUMNS: u16 = 48;
pub const MESSAGE_ROWS: usize = 3;
pub const FAILED: &str = "Authentication failed";
pub const UNAVAILABLE: &str = "Authentication unavailable";
pub const CURSOR: char = '▏';
/// Columns the field keeps for what is typed and the cursor, however long the PAM prompt.
const MIN_FIELD: usize = 8;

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
