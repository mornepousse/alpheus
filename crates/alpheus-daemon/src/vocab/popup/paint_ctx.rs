//! What painting a popup reads of the rest of the daemon.
//!
//! This is the one vocabulary type that names a paint type (`Fonts`, whose glyph caches change as
//! a popup is drawn) besides the theme's roles.
//!
//! See: docs/features/bar.md

use alpheus_common::theme::Roles;
use alpheus_paint::fonts::Fonts;

/// What painting a popup reads of the rest of `App`: the fonts (their glyph caches change), the
/// roles, the bar's row height and its band offset (`placement::band_offset`). A borrow made at the
/// call (`popups::paint::split`), never kept.
pub struct PaintCtx<'a> {
    pub fonts: &'a mut Fonts,
    pub roles: &'a Roles,
    pub height: u32,
    pub band: (u32, u32),
}

impl<'a> PaintCtx<'a> {
    pub fn new(fonts: &'a mut Fonts, roles: &'a Roles, height: u32, band: (u32, u32)) -> Self {
        PaintCtx { fonts, roles, height, band }
    }
}
