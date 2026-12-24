//! `GlyphCheck`, whether the fonts draw a text.

/// Whether the fonts draw a text: the view asks it of the symbol rows it shows (`Fonts::has_glyphs`),
/// so a row whose glyph is missing is marked, never hidden.
pub trait GlyphCheck {
    fn has_glyphs(&mut self, text: &str) -> bool;
}

/// The check of a caller with no fonts (a click, a test): nothing is missing.
pub(in crate::view) struct AllDrawn;

impl GlyphCheck for AllDrawn {
    fn has_glyphs(&mut self, _: &str) -> bool {
        true
    }
}

impl GlyphCheck for alpheus_paint::fonts::Fonts {
    fn has_glyphs(&mut self, text: &str) -> bool {
        alpheus_paint::fonts::Fonts::has_glyphs(self, text)
    }
}
