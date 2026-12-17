//! The home page's demo desktop (`site/desktop-data.js`) follows the code: its preset colours are
//! the ones of `presets.rs`, and every bar style it offers exists.
//!
//! See: docs/superpowers/specs/2026-12-16-site-docs-vitrine-design.md ("The living desktop").

use alpheus_common::theme::presets::{PRESETS, preset};
use alpheus_common::theme::settings::BarStyle;
use alpheus_common::theme::{Rgb, Roles};

const BEGIN: &str = "// BEGIN presets (generated: crates/alpheus-common/tests/site_demo.rs prints it)";
const END: &str = "// END presets";

fn data() -> String {
    let path = format!("{}/../../site/desktop-data.js", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn variant(r: &Roles) -> String {
    let h = &r.hues;
    let fields = [
        ("bar_bg", r.bar_bg),
        ("pill_bg", r.pill_bg),
        ("popup_bg", r.popup_bg),
        ("fg", r.fg),
        ("fg_dim", r.fg_dim),
        ("accent", r.accent),
        ("on_accent", r.on_accent),
        ("red", h.red),
        ("orange", h.orange),
        ("yellow", h.yellow),
        ("green", h.green),
        ("cyan", h.cyan),
        ("blue", h.blue),
        ("purple", h.purple),
    ];
    let body: Vec<String> = fields.iter().map(|(k, c)| format!("{k}: \"{}\"", hex(*c))).collect();
    format!("{{ {} }}", body.join(", "))
}

fn expected_block() -> String {
    let mut out = String::new();
    for p in PRESETS {
        let light = p.light.as_ref().map_or("null".to_string(), variant);
        out.push_str(&format!("  {{ name: \"{}\", dark: {}, light: {} }},\n", p.name, variant(&p.dark), light));
    }
    out
}

#[test]
fn presets_block_matches_the_themes() {
    let text = data();
    let begin = text.find(BEGIN).expect("BEGIN line") + BEGIN.len() + 1;
    let end = text.find(END).expect("END line");
    let block = &text[begin..end];
    let expected = expected_block();
    assert_eq!(block, expected, "site/desktop-data.js is out of date; the block between the markers must be:\n{expected}");
}

#[test]
fn every_offered_style_is_a_bar_style() {
    let text = data();
    let start = text.find("STYLES = [").expect("STYLES array") + "STYLES = [".len();
    let end = start + text[start..].find(']').expect("end of STYLES");
    let names: Vec<&str> = text[start..end].split('"').skip(1).step_by(2).collect();
    assert!(!names.is_empty(), "STYLES is empty");
    for n in names {
        assert!(BarStyle::from_name(n).is_some(), "{n} is not a bar style");
    }
}

/// `#desk`'s custom properties in the CSS text from `from` up to the next `}`, as `--d-x: #rrggbb`.
fn desk_block(css: &str, from: usize) -> String {
    let end = from + css[from..].find('}').expect("end of block");
    let names = ["bar", "pill", "popup", "fg", "dim", "accent", "on-accent", "red", "orange", "yellow", "green", "cyan", "blue", "purple"];
    let mut out = String::new();
    for css_name in names {
        let key = format!("--d-{css_name}: ");
        let at = css[from..end].find(&key).unwrap_or_else(|| panic!("{key} missing")) + from + key.len();
        out.push_str(&format!("{css_name}={};", &css[at..at + 7]));
    }
    out
}

fn ink_expected(r: &Roles) -> String {
    let h = &r.hues;
    let cols = [
        r.bar_bg,
        r.pill_bg,
        r.popup_bg,
        r.fg,
        r.fg_dim,
        r.accent,
        r.on_accent,
        h.red,
        h.orange,
        h.yellow,
        h.green,
        h.cyan,
        h.blue,
        h.purple,
    ];
    let names = ["bar", "pill", "popup", "fg", "dim", "accent", "on-accent", "red", "orange", "yellow", "green", "cyan", "blue", "purple"];
    names.iter().zip(cols).map(|(n, c)| format!("{n}={};", hex(c))).collect()
}

#[test]
fn desk_css_defaults_are_ink() {
    let path = format!("{}/../../site/style.css", env!("CARGO_MANIFEST_DIR"));
    let css = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let ink = preset("ink").expect("ink");
    let dark = css.find("#desk {").expect("#desk defaults");
    assert_eq!(desk_block(&css, dark), ink_expected(&ink.dark), "dark defaults");
    let light = dark + css[dark..].find("@media (prefers-color-scheme: light)").expect("light block");
    let light = light + css[light..].find("#desk {").expect("#desk light");
    assert_eq!(desk_block(&css, light), ink_expected(ink.light.as_ref().expect("ink light")), "light defaults");
}
