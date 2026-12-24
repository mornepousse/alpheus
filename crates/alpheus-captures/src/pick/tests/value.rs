//! Tests of the picked value's text (`value.rs`).

use crate::pick::value::{DEFAULT_FORMAT, value_text};
use alpheus_common::theme::rgb::Rgb;

#[test]
fn the_value_is_uppercase_hex_by_default() {
    assert_eq!(value_text(Rgb(0x1a, 0x2b, 0xfc), DEFAULT_FORMAT), "#1A2BFC");
    assert_eq!(value_text(Rgb(0, 0, 0), DEFAULT_FORMAT), "#000000");
    assert_eq!(value_text(Rgb(255, 255, 255), "{hex}"), "#FFFFFF");
    assert_eq!(DEFAULT_FORMAT, alpheus_config::commands::captures_config::CapturesConfig::default().pick_format, "the config's default");
}

#[test]
fn pick_format_fills_r_g_b_hex() {
    let c = Rgb(26, 43, 252);
    assert_eq!(value_text(c, "rgb({r}, {g}, {b})"), "rgb(26, 43, 252)");
    assert_eq!(value_text(c, "{r} {g} {b} {hex}"), "26 43 252 #1A2BFC");
    assert_eq!(value_text(c, "{b}{b}"), "252252", "each placeholder as often as it is written");
    assert_eq!(value_text(c, "colour"), "colour", "no placeholder: the text as written");
    assert_eq!(value_text(c, "{x} {r"), "{x} {r", "anything else stays as written");
    assert_eq!(value_text(c, "{{r}}"), "{26}");
}
