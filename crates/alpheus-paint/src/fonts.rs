//! The font system and glyph rasterising: fonts loaded once, glyphs shaped and cached.
//!
//! Bounded memory: the font database holds only the faces that turn out to be useful (cosmic-text
//! would otherwise parse every monospace face it can find at start), and the glyph cache is
//! trimmed past `MAX_CACHE` entries to the half most recently drawn. A character with no glyph in the family or any fallback is
//! not drawn at all, rather than drawn as the resolved face's `.notdef` box.

use crate::border::frame::Frame;
use crate::border::ink::Ink;
use crate::glyphs::blend::blend;
use crate::glyphs::inventory::{find_replacement, font_inventory, no_upright_face, useful_database};
use crate::glyphs::shaped_glyph::{ShapedGlyph, attrs, is_unchecked, shape};
use crate::masks::mask_cache::MaskCache;
use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::rgb::Rgb;
use cosmic_text::{Buffer, CacheKey, Color, FontSystem, Metrics, Shaping, SwashCache};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Rasterized glyphs kept at most (≈ 1 MB at 14 px).
pub const MAX_CACHE: usize = 2048;
/// How many times the text's size a tile's glyph is drawn at, from the same face (the P1 render's
/// tiles), when it fits.
pub const TILE_GLYPH_ZOOM: f32 = 1.75;

pub struct Fonts {
    pub fs: FontSystem,
    pub cache: SwashCache,
    /// The `clock` of each cached glyph's latest draw: what `glyph` ranks to trim `cache`
    /// (8 B of value and a key per entry, at most `MAX_CACHE` entries, about 100 KB).
    pub last_use: HashMap<CacheKey, u64>,
    /// Counts `glyph` calls, to stamp `last_use`.
    pub clock: u64,
    pub buffer: Buffer,
    pub family: String,
    pub size: f32,
    pub height: u32,
    pub scale: i32,
    pub advance: f32,
    /// Advance already measured for each scale seen (a small table: in
    /// practice there are only ever a handful of distinct scales per
    /// session). Avoids reshaping "M" on every alternation.
    pub advances: Vec<(i32, f32)>,
    /// The frame already measured for each scale seen, around text or around shapes (like `advances`).
    pub frames: Vec<(i32, bool, Frame)>,
    /// `shape`'s result, memoized per (char, bold): cosmic-text otherwise
    /// reshapes the exact same glyph on every cell, column and redraw.
    /// Bounded like `cache` (`MAX_CACHE`, cleared past it); also cleared on
    /// a scale change (`set_scale`), since a shape's `cache_key` and
    /// physical offsets are only valid for the metrics they were measured
    /// at.
    /// A tile's glyph, drawn larger (`TILE_GLYPH_ZOOM`), is memoized apart: (char, bold, zoomed).
    pub shapes: HashMap<(char, bool, bool), Rc<[ShapedGlyph]>>,
    /// The bar shapes' corner masks, made on first use per radius and scale.
    pub masks: MaskCache,
}

impl Fonts {
    pub fn load(font: &FontConfig, height: u32) -> Result<(Fonts, Option<String>), String> {
        let directory = std::env::var_os("ALPHEUS_POLICES")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| option_env!("ALPHEUS_POLICES").map(PathBuf::from));
        Self::from_dir(directory.as_deref(), font, height)
    }

    pub fn from_dir(directory: Option<&Path>, font: &FontConfig, height: u32) -> Result<(Fonts, Option<String>), String> {
        // 1. Inventory (metadata only, discarded afterwards): the package's
        //    directory, then the system fonts if a family is missing from it.
        let inventory = font_inventory(directory, font);
        let mut warnings = Vec::new();
        let family = if no_upright_face(&inventory, &font.family) {
            // Absent, or present only in italic/oblique (no upright face):
            // treated the same, a replacement and a warning.
            let replacement = find_replacement(inventory.faces())
                .ok_or_else(|| format!("no monospace font available (font \"{}\" not found)", font.family))?;
            warnings.push(format!("font \"{}\" not found, replaced by \"{replacement}\"", font.family));
            replacement
        } else {
            font.family.clone()
        };
        // 2. Final database: only the useful faces.
        let mut db = useful_database(&inventory, &family, font, &mut warnings);
        drop(inventory);
        crate::memory::release_memory();
        db.set_monospace_family(family.clone());
        // The locale only steers cosmic-text's font fallback, never any
        // visible text.
        let mut fs = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let buffer = Buffer::new(&mut fs, Metrics::new(font.size, height as f32));
        let mut p = Fonts {
            fs,
            cache: SwashCache::new(),
            last_use: HashMap::new(),
            clock: 0,
            buffer,
            family,
            size: font.size,
            height,
            scale: 0,
            advance: 0.0,
            advances: Vec::new(),
            frames: Vec::new(),
            shapes: HashMap::new(),
            masks: MaskCache::default(),
        };
        p.set_scale(1);
        let warning = (!warnings.is_empty()).then(|| warnings.join(" ; "));
        Ok((p, warning))
    }

    pub fn family(&self) -> &str {
        &self.family
    }

    /// Faces in cosmic-text's database (memory guard).
    pub fn loaded_faces(&self) -> usize {
        self.fs.db().len()
    }

    /// Rasterized glyphs in cache (memory guard).
    pub fn cached_glyphs(&self) -> usize {
        self.cache.image_cache.len()
    }

    /// Memoized (char, bold) shapes (memory guard).
    pub fn shaped_glyphs(&self) -> usize {
        self.shapes.len()
    }

    /// Corner masks made so far (memory guard: none until a rounded style paints).
    pub fn corner_masks(&self) -> usize {
        self.masks.len()
    }

    /// Size and metrics for scale `e`; measures a cell's advance (memorized
    /// per scale: never remeasured twice). The glyph cache is NOT cleared
    /// here: its swash keys include the size, so glyphs from several scales
    /// coexist (screens at scale 1 and 2 drawn in alternation);
    /// `MAX_CACHE`, in `glyph`, remains the only memory bound.
    pub fn set_scale(&mut self, e: i32) {
        let e = e.max(1);
        if e == self.scale {
            return;
        }
        self.scale = e;
        // A shape's `cache_key` and physical offsets are only valid for the
        // metrics (font size) they were measured at: a scale change makes
        // every memoized shape stale.
        self.shapes.clear();
        let (t, h) = (self.size * e as f32, (self.height * e as u32) as f32);
        self.buffer.set_metrics_and_size(Metrics::new(t, h), None, Some(h));
        self.advance = match self.advances.iter().find(|(scale, _)| *scale == e) {
            Some((_, advance)) => *advance,
            None => {
                self.buffer.set_text("M", &attrs(&self.family, false), Shaping::Advanced, None);
                self.buffer.shape_until_scroll(&mut self.fs, false);
                let advance = self.buffer.layout_runs().flat_map(|r| r.glyphs.iter()).map(|g| g.w).next().unwrap_or(t * 0.6);
                self.advances.push((e, advance));
                advance
            }
        };
    }

    pub fn advance(&mut self, scale: i32) -> f32 {
        self.set_scale(scale);
        self.advance
    }

    /// The frame of boxed surfaces at `scale`, measured once per scale from the font itself.
    pub fn frame(&mut self, scale: i32) -> Frame {
        self.frame_around(scale, false)
    }

    /// The frame of a box whose outermost content is shapes (`around_shapes`) or letters, at `scale`
    /// (`Frame::around_shapes`, `Frame::new`), measured once per scale.
    pub fn frame_around(&mut self, scale: i32, shapes: bool) -> Frame {
        self.set_scale(scale);
        if let Some((.., f)) = self.frames.iter().find(|(s, e, _)| *s == self.scale && *e == shapes) {
            return *f;
        }
        let ink = self.measure_ink();
        let frame = if shapes { Frame::around_shapes(self.scale, self.advance, ink) } else { Frame::new(self.scale, self.advance, ink) };
        self.frames.push((self.scale, shapes, frame));
        frame
    }

    /// The ink of a capital "E" in a row, at the current scale (a cap-height letter with a
    /// stem on its left: the same edges every text in the boxes starts from).
    pub fn measure_ink(&mut self) -> Ink {
        let row = (self.height * self.scale as u32) as i32;
        let (mut left, mut top, mut bottom) = (i32::MAX, i32::MAX, i32::MIN);
        for g in self.shaped('E', false).iter() {
            self.cache.with_pixels(&mut self.fs, g.cache_key, Color::rgb(255, 255, 255), |dx, dy, c| {
                if c.a() > 0 {
                    left = left.min(g.dx + dx);
                    top = top.min(g.y + dy);
                    bottom = bottom.max(g.y + dy);
                }
            });
        }
        if top > bottom {
            // No glyph for it (cannot happen with a monospace face, but never a panic): a plain guess.
            return Ink { left: 0, top: (row / 4).max(0) as u32, bottom: (row / 4).max(0) as u32 };
        }
        Ink { left: left.max(0) as u32, top: top.max(0) as u32, bottom: (row - 1 - bottom).max(0) as u32 }
    }

    /// Left edge of cell `col`, px from the cells' origin, at the current scale.
    pub fn edge(&self, col: usize) -> u32 {
        ((col as f32) * self.advance).round() as u32
    }

    /// `shape`'s result for (`ch`, `bold`) at the current scale, memoized:
    /// cosmic-text otherwise reshapes the exact same glyph on every cell,
    /// column and redraw it appears in. Bounded like `cache` (`MAX_CACHE`):
    /// past the ceiling we start over from an empty memo, same as the
    /// rasterized glyph cache does.
    /// Shared, not copied: a hit costs a reference count, never an allocation per glyph drawn.
    pub fn shaped(&mut self, ch: char, bold: bool) -> Rc<[ShapedGlyph]> {
        self.shaped_at(ch, bold, false)
    }

    /// `shaped`, at the text's size or, `zoomed`, a tile glyph's (`TILE_GLYPH_ZOOM`).
    pub fn shaped_at(&mut self, ch: char, bold: bool, zoomed: bool) -> Rc<[ShapedGlyph]> {
        if let Some(s) = self.shapes.get(&(ch, bold, zoomed)) {
            return Rc::clone(s);
        }
        if self.shapes.len() >= MAX_CACHE {
            self.shapes.clear();
        }
        let zoom = if zoomed { TILE_GLYPH_ZOOM } else { 1.0 };
        let s: Rc<[ShapedGlyph]> = shape(&mut self.fs, &mut self.buffer, &self.family, ch, bold, zoom).into();
        self.shapes.insert((ch, bold, zoomed), Rc::clone(&s));
        s
    }

    /// Whether the fonts draw every character of `text`. U+FE0F, U+FE0E, U+200D, the skin-tone
    /// modifiers and the tag characters are not checked: they join or select, and draw nothing
    /// of their own; nor are the spaces. Shapes through the `shapes` memo, so it adds no cache.
    pub fn has_glyphs(&mut self, text: &str) -> bool {
        text.chars().filter(|&c| !is_unchecked(c)).all(|c| !self.shaped(c, false).is_empty())
    }

    /// The inked pixels' bounds (left, top, right, bottom, inclusive) of `shaped` drawn at the
    /// origin, None when it inks nothing.
    pub fn ink_bounds(&mut self, shaped: &[ShapedGlyph], base: Color) -> Option<(i32, i32, i32, i32)> {
        let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for g in shaped {
            self.cache.with_pixels(&mut self.fs, g.cache_key, base, |dx, dy, c| {
                if c.a() > 0 {
                    (left, right) = (left.min(g.dx + dx), right.max(g.dx + dx));
                    (top, bottom) = (top.min(g.y + dy), bottom.max(g.y + dy));
                }
            });
        }
        (left <= right).then_some((left, top, right, bottom))
    }

    /// Drops the glyphs drawn least recently: keeps those stamped after the median of `last_use`
    /// (fewer than half; a glyph only measured by `ink_bounds` has no stamp and goes first).
    fn evict_cold(&mut self) {
        let stamp = |last_use: &HashMap<CacheKey, u64>, key: &CacheKey| last_use.get(key).copied().unwrap_or(0);
        let mut stamps: Vec<u64> = self.cache.image_cache.keys().map(|k| stamp(&self.last_use, k)).collect();
        let middle = stamps.len() / 2;
        let median = *stamps.select_nth_unstable(middle).1;
        let last_use = &self.last_use;
        self.cache.image_cache.retain(|k, _| stamp(last_use, k) > median);
        self.cache.outline_command_cache.retain(|k, _| stamp(last_use, k) > median);
        self.last_use.retain(|_, s| *s > median);
    }

    /// `ch` in `ink` from `x0`, its pixels kept to the buffer's rows [rows.0, rows.1).
    #[allow(clippy::too_many_arguments)]
    pub fn glyph(&mut self, ch: char, bold: bool, x0: f32, ink: Rgb, px: &mut [u8], width: u32, rows: (u32, u32)) {
        // Bounded memory: past the ceiling, only the half drawn most recently is kept, so the
        // glyphs in use (the bar's icons) are not rasterized again after every trim.
        if self.cache.image_cache.len() >= MAX_CACHE {
            self.evict_cold();
        }
        self.clock += 1;
        let Rgb(r, g, b) = ink;
        let base = Color::rgb(r, g, b);
        // `x0` is always an exact integer physical pixel (`paint`'s `edge`
        // rounds it): adding it to `dx` (the shape measured at `x0 = 0`)
        // lands on the same subpixel bin, hence the same `cache_key`, as
        // reshaping at this exact `x0` would (see `ShapedGlyph`'s doc).
        let x0 = x0.round() as i32;
        for g in self.shaped(ch, bold).iter() {
            let tint = g.color_opt.unwrap_or(base);
            self.last_use.insert(g.cache_key, self.clock);
            self.cache.with_pixels(&mut self.fs, g.cache_key, tint, |dx, dy, c| {
                let y = g.y + dy;
                if y >= i32::try_from(rows.0).unwrap_or(i32::MAX) {
                    blend(px, width, rows.1, x0 + g.dx + dx, y, c);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded() -> Fonts {
        Fonts::load(&FontConfig::default(), 20).expect("a monospace font (nix develop)").0
    }

    #[test]
    fn has_glyphs_sees_a_missing_character() {
        let mut fonts = loaded();
        assert!(fonts.has_glyphs("a"));
        assert!(!fonts.has_glyphs("\u{10FFFD}"));
        assert!(!fonts.has_glyphs("a\u{10FFFD}"));
    }

    #[test]
    fn ignorable_code_points_are_not_checked() {
        let mut fonts = loaded();
        assert!(fonts.has_glyphs("a\u{FE0F}\u{FE0E}\u{200D}\u{1F3FD}\u{E0067}"));
    }

    #[test]
    fn a_space_is_never_looked_up() {
        // The helper is tested apart from `has_glyphs`: it decides without any font, so this holds
        // whatever fonts are installed, while a space draws nothing and is not a missing glyph.
        for c in [' ', '\u{00A0}', '\u{2003}', '\u{3000}'] {
            assert!(is_unchecked(c), "{c:?}");
        }
        assert!(is_unchecked('\u{FE0F}') && !is_unchecked('a') && !is_unchecked('\u{10FFFD}'));
    }

    /// One draw of `ch` at the current scale; true when its first glyph was already cached.
    fn draw(fonts: &mut Fonts, ch: char) -> bool {
        let key = fonts.shaped(ch, false)[0].cache_key;
        let cached = fonts.cache.image_cache.contains_key(&key);
        let mut px = vec![0u8; 256 * 256 * 4];
        fonts.glyph(ch, false, 0.0, Rgb(255, 255, 255), &mut px, 256, (0, 256));
        cached
    }

    /// Every printable ASCII character at the current scale.
    fn draw_ascii(fonts: &mut Fonts) {
        for ch in '!'..='~' {
            draw(fonts, ch);
        }
    }

    /// The glyph cache's size past which `glyph` evicts, and the most one call adds beyond it.
    const SLACK: usize = 8;

    #[test]
    fn the_cache_stays_within_its_bound() {
        let mut fonts = Fonts::load(&FontConfig::default(), 8).expect("a monospace font").0;
        let mut overflowed = false;
        for scale in 1..=40 {
            fonts.set_scale(scale);
            draw_ascii(&mut fonts);
            overflowed |= scale > 22;
            assert!(fonts.cache.image_cache.len() < MAX_CACHE + SLACK, "scale {scale}");
        }
        assert!(overflowed);
    }

    #[test]
    fn a_glyph_in_use_survives_an_overflow() {
        let mut fonts = Fonts::load(&FontConfig::default(), 8).expect("a monospace font").0;
        draw(&mut fonts, 'W');
        for scale in 2..=40 {
            fonts.set_scale(scale);
            draw_ascii(&mut fonts);
            fonts.set_scale(1);
            assert!(draw(&mut fonts, 'W'), "rasterised again at scale {scale}");
        }
    }

    #[test]
    fn a_glyph_never_reused_is_the_one_evicted() {
        let mut fonts = Fonts::load(&FontConfig::default(), 8).expect("a monospace font").0;
        let key = fonts.shaped('Q', false)[0].cache_key;
        draw(&mut fonts, 'Q');
        for scale in 2..=40 {
            fonts.set_scale(scale);
            draw_ascii(&mut fonts);
        }
        assert!(!fonts.cache.image_cache.contains_key(&key));
    }

    #[test]
    fn an_overflow_keeps_the_recent_glyphs_not_nothing() {
        let mut fonts = Fonts::load(&FontConfig::default(), 8).expect("a monospace font").0;
        let mut before = 0;
        let mut evicted = false;
        for scale in 1..=40 {
            fonts.set_scale(scale);
            draw_ascii(&mut fonts);
            let len = fonts.cache.image_cache.len();
            if len < before {
                // A clear-all would leave one scale's glyphs (95) right after the reset.
                assert!(len >= MAX_CACHE / 4, "scale {scale}: {len} left after {before}");
                evicted = true;
            }
            before = len;
        }
        assert!(evicted);
    }

    /// Frames of a bar: fifty icons at scale 1 every frame, then the same fifty at a scale that
    /// changes every frame (cold ones). Returns the glyphs rasterised and the time taken.
    fn bar_frames(clear_all: bool) -> (usize, std::time::Duration) {
        let mut fonts = Fonts::load(&FontConfig::default(), 8).expect("a monospace font").0;
        let icons: Vec<char> = ('A'..='z').take(50).collect();
        let (mut rasterised, start) = (0, std::time::Instant::now());
        for frame in 0..600usize {
            let cold = 2 + frame % 50;
            for (scale, chars) in [(1, &icons[..]), (cold as i32, &icons[..])] {
                fonts.set_scale(scale);
                for &ch in chars {
                    if clear_all && fonts.cache.image_cache.len() >= MAX_CACHE {
                        fonts.cache.image_cache.clear();
                        fonts.cache.outline_command_cache.clear();
                    }
                    rasterised += usize::from(!draw(&mut fonts, ch));
                }
            }
        }
        (rasterised, start.elapsed())
    }

    #[test]
    #[ignore = "benchmark"]
    fn bench_glyph_cache_eviction() {
        let (old, old_time) = bar_frames(true);
        let (new, new_time) = bar_frames(false);
        println!("clear-all: {old} rasterised in {old_time:?}; trimmed: {new} rasterised in {new_time:?}");
        assert!(new < old);
    }

    #[test]
    fn a_space_is_a_blank_glyph_not_a_missing_one() {
        let mut fonts = loaded();
        assert!(fonts.has_glyphs(" "));
        assert!(fonts.has_glyphs("\u{00A0}"));
        assert!(fonts.has_glyphs("\u{2003}"));
    }
}
