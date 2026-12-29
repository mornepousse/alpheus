//! `Body`, what sits under the card's notice.

use super::picture::picture_view::PictureView;
use crate::input::field::field_view::FieldView;

/// What sits under the notice: a password field, nothing (a confirmation card), or a picture and
/// the labelled lines beside it (the Wi-Fi QR code).
pub enum Body<'a> {
    Field(FieldView<'a>),
    Confirm,
    Picture(PictureView<'a>),
}
