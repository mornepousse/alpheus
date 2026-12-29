//! `Relation`, the side of its reference a screen sits on, and the position that gives.

use super::align::Align;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    RightOf,
    LeftOf,
    Above,
    Below,
}

impl Relation {
    pub const ALL: [Relation; 4] = [Relation::RightOf, Relation::LeftOf, Relation::Above, Relation::Below];

    pub fn label(self) -> &'static str {
        match self {
            Relation::RightOf => "right of",
            Relation::LeftOf => "left of",
            Relation::Above => "above",
            Relation::Below => "below",
        }
    }

    /// Side by side (the alignment is then vertical).
    pub(super) fn horizontal(self) -> bool {
        matches!(self, Relation::RightOf | Relation::LeftOf)
    }
}

/// Start of the screen (length `len`) along an edge that begins at `r0`
/// and measures `rlen`.
fn along(r0: i32, rlen: i32, len: i32, align: Align) -> i32 {
    match align {
        Align::Start => r0,
        Align::Center => r0 + (f64::from(rlen - len) / 2.0).round() as i32,
        Align::End => r0 + rlen - len,
    }
}

/// Position of a screen of size `size` placed `rel` of a reference laid at
/// `r` (top-left corner) with size `rsize`.
pub(super) fn next_to(r: (i32, i32), rsize: (i32, i32), size: (i32, i32), rel: Relation, align: Align) -> (i32, i32) {
    let ((rx, ry), (rw, rh), (w, h)) = (r, rsize, size);
    match rel {
        Relation::RightOf => (rx + rw, along(ry, rh, h, align)),
        Relation::LeftOf => (rx - w, along(ry, rh, h, align)),
        Relation::Below => (along(rx, rw, w, align), ry + rh),
        Relation::Above => (along(rx, rw, w, align), ry - h),
    }
}
