//! `ShapedGlyph`, one glyph shaped for a character, and the code points that draw nothing.

use cosmic_text::{Attrs, Buffer, CacheKey, Color, Family, FontSystem, Shaping, Weight};

/// Everything `glyph` needs to blend one shaped glyph, for a given (char,
/// bold) pair at the current scale — computed once by `shaped`, cached, and
/// reused on every later cell, column, scale or redraw.
///
/// A cell's left edge (`x0`, see `paint`'s `edge`) is always an exact
/// integer physical pixel: shifting the glyph by an integer leaves its
/// swash subpixel bin, and therefore its rasterized `cache_key`, unchanged
/// (`cosmic_text::glyph_cache::SubpixelBin` bins on the fractional part of
/// the position alone), and shifts its physical x by that same integer.
/// `dx` below is this glyph's physical x measured at `x0 = 0`: the real
/// draw position for any cell is just `x0 + dx`, no reshaping needed.
#[derive(Clone, Copy)]
pub struct ShapedGlyph {
    pub cache_key: CacheKey,
    /// Physical x at `x0 = 0`; add the cell's integer left edge to place it.
    pub dx: i32,
    /// Physical y (the line's baseline plus the glyph's own y): independent
    /// of the column, constant for the whole (single-line) buffer.
    pub y: i32,
    pub color_opt: Option<Color>,
}

pub fn attrs(family: &str, bold: bool) -> Attrs<'_> {
    let a = Attrs::new().family(Family::Name(family));
    if bold { a.weight(Weight::BOLD) } else { a }
}

/// Shapes `ch` (bold or not) at the buffer's current scale and metrics,
/// collecting every glyph cosmic-text produces for it (almost always
/// exactly one — a lone `char` can still decompose into several glyphs
/// through font fallback or shaping rules, so this never assumes a single
/// result).
///
/// Masking: a glyph whose id is 0 (`.notdef`, reserved by the OpenType spec
/// for exactly this — no face, neither `family` nor any configured
/// fallback, has a cmap entry for `ch`) is dropped here rather than kept
/// for `glyph` to draw. Left in, it would paint whatever "missing glyph"
/// box the resolved face happens to use for `.notdef` (the bug this masks:
/// window-manager spinners and odd title symbols outside every loaded
/// font). Dropping it here, before a `ShapedGlyph` is ever produced, costs
/// nothing extra in `glyph` and needs no change to `Grid::write`'s column
/// accounting: the cell stays exactly as wide as the character's own
/// width already made it, just with nothing painted into it.
///
/// `zoom` rasterises the glyph that many times larger from the same face and shaping (a tile's
/// glyph): cosmic-text scales the size in its `CacheKey`, so no second buffer or font system.
pub(crate) fn shape(fs: &mut FontSystem, buffer: &mut Buffer, family: &str, ch: char, bold: bool, zoom: f32) -> Vec<ShapedGlyph> {
    let mut s = [0u8; 4];
    buffer.set_text(ch.encode_utf8(&mut s), &attrs(family, bold), Shaping::Advanced, None);
    buffer.shape_until_scroll(fs, false);
    let mut shaped = Vec::new();
    for run in buffer.layout_runs() {
        for gl in run.glyphs {
            if gl.glyph_id == 0 {
                continue;
            }
            let phys = gl.physical((-gl.x * zoom, 0.0), zoom);
            shaped.push(ShapedGlyph { cache_key: phys.cache_key, dx: phys.x, y: run.line_y as i32 + phys.y, color_opt: gl.color_opt });
        }
    }
    shaped
}

/// A code point that joins or selects and draws nothing of its own: the glyph check skips it
/// (`Fonts::has_glyphs`), and a symbol's code point note does not count it.
pub fn is_ignorable(c: char) -> bool {
    matches!(c, '\u{FE0F}' | '\u{FE0E}' | '\u{200D}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}')
}

/// A code point `Fonts::has_glyphs` does not look up: the ignorable ones, and the spaces, which
/// draw nothing by design (a font without a space glyph does not make a space row "missing").
pub(crate) fn is_unchecked(c: char) -> bool {
    is_ignorable(c) || c.is_whitespace()
}
