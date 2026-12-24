//! `PictureView`, a picture card's body, and the rows of such a card.

use unicode_width::UnicodeWidthStr;

use super::Picture;
use crate::card::body::Body;
use crate::card::span::{Span, span};
use crate::card::text::{fit, hard_wrap, wrap};
use crate::card::tone::Tone;
use crate::card::view::{MESSAGE_ROWS, View};

/// A picture card's body: the picture, none for a refusal, and the (label, value) lines under it.
/// The values are owned by the driver (a `&str` slice cannot be lent out of a driver that builds
/// them), which wipes what it holds.
pub struct PictureView<'a> {
    pub picture: Option<&'a Picture>,
    pub pairs: &'a [(&'static str, String)],
}

/// A picture card's rows: title, the pairs (labels padded to the widest + 2, values wrapped under
/// their own column), the message when there is one, keys.
pub(in crate::card) fn picture_rows(view: &View, pictured: &PictureView, inner: usize) -> Vec<Vec<Span>> {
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
