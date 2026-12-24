use crate::fonts::{Fonts, MAX_CACHE};
use crate::glyphs::shaped_glyph::is_unchecked;
use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::rgb::Rgb;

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
