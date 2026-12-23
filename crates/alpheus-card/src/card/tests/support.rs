//! What the tests of the card's rows share: sample labels, a field card's rows, a row's text and width.

use unicode_width::UnicodeWidthStr;

use crate::card::body::Body;
use crate::card::span::Span;
use crate::card::tone::Tone;
use crate::card::view::{COLUMNS, View, rows};
use crate::input::field::field_view::FieldView;
use crate::input::field::notice::Notice;
use crate::input::field::shown::Shown;

pub(super) fn span(text: &str, tone: Tone) -> Span {
    Span { text: text.into(), tone }
}

pub(super) fn text(row: &[Span]) -> String {
    row.iter().map(|s| s.text.as_str()).collect()
}

pub(super) fn width(row: &[Span]) -> usize {
    text(row).width()
}

// Sample labels (the polkit prompt's; its own tests pin its rows against production).
pub(super) const TITLE: &str = "\u{f023} Authentication required";

pub(super) const KEYS: &str = "⏎ Authenticate  Esc Cancel";

pub(super) const KEYS_TAB: &str = "  Tab User";

pub(super) fn keys_for(users: &[String]) -> String {
    if users.len() > 1 { format!("{KEYS}{KEYS_TAB}") } else { KEYS.to_string() }
}

pub(super) fn field(prompt: &'static str, shown: Shown<'static>) -> FieldView<'static> {
    FieldView { prompt, shown }
}

pub(super) fn one(users: &[String], notice: Option<&Notice>, f: FieldView<'_>, msg: &str) -> Vec<Vec<Span>> {
    let keys = keys_for(users);
    rows(&View { title: TITLE, message: msg, users, chosen: 0, notice, body: Body::Field(f), keys: &keys }, COLUMNS)
}

pub(super) fn alice() -> Vec<String> {
    vec!["alice".into()]
}
