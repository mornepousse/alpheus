//! WCAG 2 contrast: relative luminance and contrast ratio.
//!
//! Used by the presets' legibility test and available to the Appearance tab later.
//!
//! Never:
//! - guess a ratio: the formula is WCAG 2's, which is what makes the presets' legibility a test and
//!   not an opinion.
//!
//! See: docs/features/themes.md ("Rules it keeps").

use super::rgb::Rgb;

/// WCAG 2 relative luminance: sRGB channels linearised (0.04045 threshold),
/// weighted 0.2126 / 0.7152 / 0.0722. 0.0 for black, 1.0 for white.
pub fn luminance(Rgb(r, g, b): Rgb) -> f32 {
    fn linear(c: u8) -> f32 {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// WCAG 2 contrast ratio, (lighter + 0.05) / (darker + 0.05): 1.0 to 21.0,
/// whatever the order of `a` and `b`.
pub fn ratio(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}
