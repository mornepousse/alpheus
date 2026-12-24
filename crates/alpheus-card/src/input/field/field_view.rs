//! `FieldView`, what the field lends to be drawn.

use super::shown::Shown;

pub struct FieldView<'a> {
    pub prompt: &'a str,
    pub shown: Shown<'a>,
}
