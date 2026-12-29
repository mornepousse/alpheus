//! What a `Shape` is, which sets its fill and its corners.

use crate::grid::tint::Tint;

/// What a `Shape` is, which sets its fill and its corners (`Fonts::paint_boxed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    /// A card on the surface: `raised`.
    Card,
    /// A capsule in its tint, a little shorter than its rows (a key, the search field).
    Chip(Tint),
    /// A chip with the tile's ring (the panel's search field and tabs): `fg_dim` over what lies
    /// under it, one logical px wide, then the fill in its tint.
    Ringed(Tint),
    /// A capsule 2 logical px more inset at the top and 1 at the bottom than a chip (a key inside a
    /// `Ringed` field), so the field's ring passes it unbroken.
    Key(Tint),
    /// The selection's band: `Tint::Selection`.
    Band,
    /// A switch, on or off: a track two cells wide from `col` (`width` is not read) and its knob.
    Switch(bool),
    /// A tool's tile: a chip in `fg_dim` over what it lies on (the list, the selected row's band,
    /// the detail card), so it shows on each; its glyph drawn larger than the text's.
    Tile,
}
