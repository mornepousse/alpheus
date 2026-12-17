//! The font system and glyph rasterising: fonts loaded once, glyphs shaped and cached.
//!
//! Bounded memory: the font database holds only the faces that turn out to be useful (cosmic-text
//! would otherwise parse every monospace face it can find at start), and the glyph cache is
//! cleared past `MAX_CACHE` entries. A character with no glyph in the family or any fallback is
//! not drawn at all, rather than drawn as the resolved face's `.notdef` box.

use crate::frame::{Frame, Ink};
use crate::masks::MaskCache;
use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::Rgb;
use cosmic_text::{Attrs, Buffer, CacheKey, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, fontdb};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Rasterized glyphs kept at most (≈ 1 MB at 14 px).
pub const MAX_CACHE: usize = 2048;
/// How many times the text's size a tile's glyph is drawn at, from the same face (the P1 render's
/// tiles), when it fits.
pub const TILE_GLYPH_ZOOM: f32 = 1.75;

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
fn shape(fs: &mut FontSystem, buffer: &mut Buffer, family: &str, ch: char, bold: bool, zoom: f32) -> Vec<ShapedGlyph> {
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
fn is_unchecked(c: char) -> bool {
    is_ignorable(c) || c.is_whitespace()
}

pub struct Fonts {
    pub fs: FontSystem,
    pub cache: SwashCache,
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

pub fn attrs(family: &str, bold: bool) -> Attrs<'_> {
    let a = Attrs::new().family(Family::Name(family));
    if bold { a.weight(Weight::BOLD) } else { a }
}

/// Blends a glyph pixel (color and coverage) onto the background.
pub fn blend(px: &mut [u8], width: u32, height: u32, x: i32, y: i32, c: Color) {
    if x < 0 || y < 0 || x as u32 >= width || y as u32 >= height {
        return;
    }
    let a = u32::from(c.a());
    if a == 0 {
        return;
    }
    // x and y are positive and in bounds here: usize right away.
    let o = (y as usize * width as usize + x as usize) * 4;
    let src = [c.b(), c.g(), c.r()];
    for k in 0..3 {
        px[o + k] = ((u32::from(src[k]) * a + u32::from(px[o + k]) * (255 - a)) / 255) as u8;
    }
    // Premultiplied "over": an opaque destination stays exactly 255 (flat, popups: unchanged);
    // a transparent or translucent one (islands, translucent) keeps a valid premultiplied pixel.
    px[o + 3] = ((255 * a + u32::from(px[o + 3]) * (255 - a)) / 255) as u8;
}

fn has_family(f: &fontdb::FaceInfo, family: &str) -> bool {
    f.families.iter().any(|(n, _)| n == family)
}

/// True if `family` has no upright face (normal style, vertical posture) in
/// the database. A family that only has italic or oblique faces is then
/// treated as absent (replacement and warning, see `from_dir`) rather than
/// silently loading no face at all.
pub fn no_upright_face(db: &fontdb::Database, family: &str) -> bool {
    !db.faces().any(|f| has_family(f, family) && f.style == fontdb::Style::Normal)
}

/// Deterministic sort key for a face, to pick a replacement: by family name
/// then path then index, never by `fontdb`'s traversal order (itself
/// `read_dir`, which changes from one machine to another).
fn sort_key(f: &fontdb::FaceInfo) -> (String, String, u32) {
    let family = f.families.first().map(|(n, _)| n.clone()).unwrap_or_default();
    let path = match &f.source {
        fontdb::Source::File(p) => p.display().to_string(),
        _ => String::new(),
    };
    (family, path, f.index)
}

/// Monospace replacement: among upright faces (normal style), the first by
/// `sort_key`, for a stable pick from one machine to another.
pub fn find_replacement<'a>(faces: impl Iterator<Item = &'a fontdb::FaceInfo>) -> Option<String> {
    faces
        .filter(|f| f.monospaced && f.style == fontdb::Style::Normal)
        .min_by_key(|f| sort_key(f))
        .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
}

/// Faces to load for a family: the regular and the bold one (normal style,
/// weight closest to 400 and to 700), with no duplicate. Returned as cloned
/// `FaceInfo` (id reset to `ID::dummy()`, see `from_dir`) rather than as a
/// `Source`: a font packaged as a collection (.ttc, common for system CJK
/// fonts) must only bring THIS face into the final database, never every
/// other face in its file.
fn useful_faces(inventory: &fontdb::Database, family: &str) -> Vec<fontdb::FaceInfo> {
    let faces: Vec<&fontdb::FaceInfo> = inventory.faces().filter(|f| has_family(f, family) && f.style == fontdb::Style::Normal).collect();
    let closest = |target: i32| faces.iter().min_by_key(|f| (i32::from(f.weight.0) - target).abs()).map(|f| f.id);
    let mut ids = Vec::new();
    for id in [closest(400), closest(700)].into_iter().flatten() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.into_iter()
        .filter_map(|id| inventory.face(id))
        .map(|f| {
            let mut info = f.clone();
            info.id = fontdb::ID::dummy();
            info
        })
        .collect()
}

/// A family's name for comparing with a file's: lower case, letters and digits only
/// ("JetBrainsMono Nerd Font" and `JetBrainsMonoNerdFont-Bold.ttf` start alike).
fn name_key(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// The font files under `dir` (subdirectories too, symlinks followed) whose name starts with one of
/// `families`' (`name_key`): the only ones worth parsing for them. Opens nothing but the directories.
fn named_font_files(dir: &Path, families: &[&str]) -> Vec<PathBuf> {
    fn walk(dir: &Path, keys: &[String], depth: u8, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            if meta.is_dir() {
                if depth > 0 {
                    walk(&path, keys, depth - 1, found);
                }
                continue;
            }
            let font = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| ["ttf", "ttc", "otf", "otc"].contains(&e.to_ascii_lowercase().as_str()));
            let key = name_key(&entry.file_name().to_string_lossy());
            if meta.is_file() && font && keys.iter().any(|k| key.starts_with(k.as_str())) {
                found.push(path);
            }
        }
    }
    let keys: Vec<String> = families.iter().map(|f| name_key(f)).collect();
    let mut found = Vec::new();
    walk(dir, &keys, 4, &mut found);
    found
}

/// The metadata of the faces of `dir` worth knowing for `families`. Parsing a face is the cost: only
/// the files named after a wanted family are parsed (the filter assumes all of a family's faces are
/// named alike: a bold under another name is lost when the upright face was found by name), and the
/// whole directory when that does not find every family (a file not named after its family, a family
/// that is not there).
pub fn directory_inventory(dir: &Path, families: &[&str]) -> fontdb::Database {
    let mut inventory = fontdb::Database::new();
    for file in named_font_files(dir, families) {
        let _ = inventory.load_font_file(file);
    }
    if families.iter().any(|f| no_upright_face(&inventory, f)) {
        inventory = fontdb::Database::new();
        inventory.load_fonts_dir(dir);
    }
    inventory
}

/// The faces on offer, metadata only: the package's directory, then the system fonts if one of the
/// configured families has no upright face there.
fn font_inventory(directory: Option<&Path>, font: &FontConfig) -> fontdb::Database {
    let mut inventory = fontdb::Database::new();
    let wanted = std::iter::once(&font.family).chain(&font.fallback);
    if let Some(d) = directory {
        let families: Vec<&str> = wanted.clone().map(String::as_str).collect();
        inventory = directory_inventory(d, &families);
    }
    if wanted.clone().any(|f| no_upright_face(&inventory, f)) {
        inventory.load_system_fonts();
    }
    inventory
}

/// The database of the faces `family` and the fallbacks need, a warning for each fallback with none.
fn useful_database(inventory: &fontdb::Database, family: &str, font: &FontConfig, warnings: &mut Vec<String>) -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for f in useful_faces(inventory, family) {
        db.push_face_info(f);
    }
    for r in &font.fallback {
        let faces = useful_faces(inventory, r);
        if faces.is_empty() {
            warnings.push(format!("fallback font \"{r}\" not found"));
        }
        for f in faces {
            db.push_face_info(f);
        }
    }
    db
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

    /// `ch` in `ink` from `x0`, its pixels kept to the buffer's rows [rows.0, rows.1).
    #[allow(clippy::too_many_arguments)]
    pub fn glyph(&mut self, ch: char, bold: bool, x0: f32, ink: Rgb, px: &mut [u8], width: u32, rows: (u32, u32)) {
        // Bounded memory: past the ceiling, we start over from an empty
        // cache (the shown glyphs are rasterized again, once).
        if self.cache.image_cache.len() >= MAX_CACHE {
            self.cache.image_cache.clear();
            self.cache.outline_command_cache.clear();
        }
        let Rgb(r, g, b) = ink;
        let base = Color::rgb(r, g, b);
        // `x0` is always an exact integer physical pixel (`paint`'s `edge`
        // rounds it): adding it to `dx` (the shape measured at `x0 = 0`)
        // lands on the same subpixel bin, hence the same `cache_key`, as
        // reshaping at this exact `x0` would (see `ShapedGlyph`'s doc).
        let x0 = x0.round() as i32;
        for g in self.shaped(ch, bold).iter() {
            let tint = g.color_opt.unwrap_or(base);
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

    #[test]
    fn a_space_is_a_blank_glyph_not_a_missing_one() {
        let mut fonts = loaded();
        assert!(fonts.has_glyphs(" "));
        assert!(fonts.has_glyphs("\u{00A0}"));
        assert!(fonts.has_glyphs("\u{2003}"));
    }

    fn dir_with(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("alpheus-fonts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in files {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        dir
    }

    fn names(dir: &Path, families: &[&str]) -> Vec<String> {
        let mut found: Vec<String> =
            named_font_files(dir, families).iter().map(|p| p.strip_prefix(dir).unwrap().display().to_string()).collect();
        found.sort();
        found
    }

    #[test]
    fn only_the_files_named_after_a_wanted_family_are_candidates() {
        let dir = dir_with(
            "named",
            &[
                "DejaVuSansMono.ttf",
                "DejaVuSansMono-Bold.TTF",
                "DejaVuSans.ttf",
                "JetBrainsMonoNerdFontMono-Regular.ttf",
                "JetBrainsMonoNLNerdFont-Bold.ttf",
                "dejavu sans mono-oblique.otf",
                "DejaVuSansMono.txt",
                "sub/DejaVuSansMono-Nested.ttf",
            ],
        );
        let found = names(&dir, &["DejaVu Sans Mono", "JetBrainsMono Nerd Font Mono"]);
        std::fs::remove_dir_all(&dir).unwrap();
        // Case, spaces and punctuation of the family are ignored; the extension must be a font's;
        // a subdirectory is searched; `DejaVuSans.ttf` is another family and `...NL...` another file.
        assert_eq!(
            found,
            [
                "DejaVuSansMono-Bold.TTF",
                "DejaVuSansMono.ttf",
                "JetBrainsMonoNerdFontMono-Regular.ttf",
                "dejavu sans mono-oblique.otf",
                "sub/DejaVuSansMono-Nested.ttf"
            ]
        );
    }

    #[test]
    fn a_directory_with_no_candidate_gives_none_so_the_caller_scans_everything() {
        let dir = dir_with("none", &["Unrelated-Regular.ttf", "Other.otf"]);
        let found = names(&dir, &["DejaVu Sans Mono"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(found.is_empty(), "{found:?}");
    }
}
