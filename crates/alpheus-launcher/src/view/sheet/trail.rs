//! `Trail`, what a row shows at its right.

use crate::view::sheet::chips::Chips;
use std::borrow::Cow;

/// What stands at the right of an item's first line, and under its name.
#[derive(Debug, Clone, Default)]
pub struct Trail<'a> {
    /// The cells of a quick key's capsule are kept at the right, whether `letter` shows.
    pub keyed: bool,
    pub letter: Option<char>,
    /// A switch: its cells are kept, drawn once the state is known (`Some(Some(on))`).
    pub switch: Option<Option<bool>>,
    /// `›`: Enter opens a level.
    pub chevron: bool,
    /// Chips on the second line, instead of the description (and no chevron).
    pub chips: Option<Chips<'a>>,
    /// Dim, right-aligned: what the old list said at the right of a row.
    pub note: Option<Cow<'a, str>>,
}
