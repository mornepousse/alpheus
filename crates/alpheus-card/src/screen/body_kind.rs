//! `BodyKind`, the kind of card a view is.

use crate::card::body::Body;

/// What sits under the notice, without the field it borrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Field,
    Confirm,
    Picture,
}

/// The kind of card a view is: the body without what it borrows.
pub fn kind_of(body: &Body) -> BodyKind {
    match body {
        Body::Field(_) => BodyKind::Field,
        Body::Confirm => BodyKind::Confirm,
        Body::Picture(_) => BodyKind::Picture,
    }
}
