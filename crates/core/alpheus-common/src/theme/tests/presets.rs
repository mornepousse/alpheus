//! The compiled-in presets: their list, their values, their size and their legibility.

use crate::theme::contrast::ratio;
use crate::theme::presets::classic::CATPPUCCIN_DARK;
use crate::theme::presets::{DEFAULT_PRESET, PRESETS, Preset, preset};
use crate::theme::rgb::Rgb;
use crate::theme::roles::Roles;

#[test]
fn the_fifteen_families_in_order() {
    let names: Vec<&str> = PRESETS.iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        [
            "catppuccin",
            "gruvbox",
            "tokyo-night",
            "rose-pine",
            "everforest",
            "kanagawa",
            "solarized",
            "nord",
            "dracula",
            "ember",
            "glacier",
            "ink",
            "hicon",
            "sorbet",
            "phosphor"
        ]
    );
}

#[test]
fn lookup_is_by_exact_name() {
    assert_eq!(preset("tokyo-night").map(|p| p.name), Some("tokyo-night"));
    assert_eq!(preset("Catppuccin"), None);
    assert_eq!(preset("wallpaper"), None);
    assert_eq!(preset(""), None);
}

#[test]
fn dark_only_presets() {
    for p in PRESETS {
        let dark_only = matches!(p.name, "nord" | "dracula" | "phosphor");
        assert_eq!(p.light.is_none(), dark_only, "{}", p.name);
    }
}

#[test]
fn the_default_roles_are_the_default_preset_dark() {
    assert_eq!(DEFAULT_PRESET.name, "catppuccin");
    assert_eq!(Roles::default(), DEFAULT_PRESET.dark);
    assert_eq!(Roles::default(), CATPPUCCIN_DARK);
}

/// One known value per half, against the official palettes (a typo guard).
#[test]
fn values_come_from_the_official_palettes() {
    let half = |name: &str, light: bool| {
        let p = preset(name).unwrap();
        if light { p.light.unwrap() } else { p.dark }
    };
    assert_eq!(half("catppuccin", true).accent, Rgb(0x88, 0x39, 0xef)); // Latte Mauve
    assert_eq!(half("catppuccin", false).bar_bg, Rgb(0x18, 0x18, 0x25)); // Mocha Mantle
    assert_eq!(half("gruvbox", false).bar_bg, Rgb(0x1d, 0x20, 0x21)); // bg0_h
    assert_eq!(half("gruvbox", true).fg, Rgb(0x3c, 0x38, 0x36)); // light fg1
    assert_eq!(half("tokyo-night", false).fg, Rgb(0xc0, 0xca, 0xf5)); // Night fg
    assert_eq!(half("tokyo-night", true).accent, Rgb(0x2e, 0x7d, 0xe9)); // Day blue
    assert_eq!(half("rose-pine", false).accent, Rgb(0xc4, 0xa7, 0xe7)); // main iris
    assert_eq!(half("rose-pine", true).fg, Rgb(0x57, 0x52, 0x79)); // Dawn text
    assert_eq!(half("everforest", false).popup_bg, Rgb(0x2d, 0x35, 0x3b)); // dark medium bg0
    assert_eq!(half("everforest", true).popup_bg, Rgb(0xfd, 0xf6, 0xe3)); // light medium bg0
    assert_eq!(half("kanagawa", false).fg, Rgb(0xdc, 0xd7, 0xba)); // fujiWhite
    assert_eq!(half("kanagawa", true).fg, Rgb(0x54, 0x54, 0x64)); // lotusInk1
    assert_eq!(half("solarized", false).bar_bg, Rgb(0x00, 0x2b, 0x36)); // base03
    assert_eq!(half("solarized", true).bar_bg, Rgb(0xfd, 0xf6, 0xe3)); // base3
    assert_eq!(half("nord", false).fg, Rgb(0xd8, 0xde, 0xe9)); // nord4
    assert_eq!(half("dracula", false).accent, Rgb(0xbd, 0x93, 0xf9)); // Purple
}

/// One known hue per half, against the official palettes (a typo guard), and the hues the
/// families lack (documented in the comments of each half).
#[test]
fn hues_come_from_the_official_palettes() {
    let hues = |name: &str, light: bool| {
        let p = preset(name).unwrap();
        if light { p.light.unwrap().hues } else { p.dark.hues }
    };
    assert_eq!(hues("catppuccin", false).cyan, Rgb(0x94, 0xe2, 0xd5)); // Mocha Teal
    assert_eq!(hues("catppuccin", true).purple, Rgb(0x88, 0x39, 0xef)); // Latte Mauve
    assert_eq!(hues("gruvbox", false).blue, Rgb(0x83, 0xa5, 0x98)); // bright_blue
    assert_eq!(hues("gruvbox", true).blue, Rgb(0x07, 0x66, 0x78)); // faded_blue
    assert_eq!(hues("tokyo-night", false).cyan, Rgb(0x7d, 0xcf, 0xff));
    assert_eq!(hues("tokyo-night", true).cyan, Rgb(0x00, 0x71, 0x97));
    assert_eq!(hues("rose-pine", false).green, Rgb(0x31, 0x74, 0x8f)); // pine
    assert_eq!(hues("rose-pine", true).red, Rgb(0xb4, 0x63, 0x7a)); // love
    assert_eq!(hues("everforest", false).purple, Rgb(0xd6, 0x99, 0xb6));
    assert_eq!(hues("kanagawa", false).red, Rgb(0xc3, 0x40, 0x43)); // autumnRed
    assert_eq!(hues("kanagawa", true).blue, Rgb(0x4d, 0x69, 0x9b)); // lotusBlue4
    assert_eq!(hues("solarized", false).purple, Rgb(0x6c, 0x71, 0xc4)); // violet
    assert_eq!(hues("nord", false).blue, Rgb(0x81, 0xa1, 0xc1)); // nord9
    assert_eq!(hues("dracula", false).cyan, Rgb(0x8b, 0xe9, 0xfd));
}

/// One role and one hue per new half, against the palette values (a typo guard).
#[test]
fn new_values_come_from_the_design_tables() {
    let dark = |name: &str| preset(name).unwrap().dark;
    let light = |name: &str| preset(name).unwrap().light.unwrap();
    assert_eq!(dark("ember").bar_bg, Rgb(0x1a, 0x14, 0x12));
    assert_eq!(light("ember").accent, Rgb(0xa8, 0x4f, 0x12));
    assert_eq!(dark("glacier").accent, Rgb(0x7f, 0xd6, 0xf2));
    assert_eq!(light("glacier").fg, Rgb(0x1d, 0x33, 0x40));
    assert_eq!(dark("ink").hues.red, Rgb(0xff, 0x5a, 0x3c));
    assert_eq!(light("ink").bar_bg, Rgb(0xec, 0xeb, 0xe6));
    assert_eq!(dark("hicon").accent, Rgb(0xff, 0xe6, 0x00));
    assert_eq!(light("hicon").accent, Rgb(0x00, 0x33, 0xcc));
    assert_eq!(dark("sorbet").hues.purple, Rgb(0xd4, 0xb3, 0xff));
    assert_eq!(light("sorbet").accent2, Rgb(0x1f, 0x8a, 0x6a));
    assert_eq!(dark("phosphor").fg, Rgb(0xb8, 0xf5, 0xb0));
    assert_eq!(dark("phosphor").hues.cyan, Rgb(0x46, 0xe8, 0xb0));
}

#[test]
fn no_two_halves_are_the_same() {
    let halves: Vec<(String, Roles)> = PRESETS
        .iter()
        .flat_map(|p| std::iter::once((format!("{} dark", p.name), p.dark)).chain(p.light.map(|l| (format!("{} light", p.name), l))))
        .collect();
    assert_eq!(halves.len(), 27);
    for (i, (a, ra)) in halves.iter().enumerate() {
        for (b, rb) in &halves[i + 1..] {
            assert_ne!(ra, rb, "{a} == {b}");
        }
    }
}

#[test]
fn a_preset_is_a_few_hundred_bytes() {
    assert_eq!(size_of::<Roles>(), 69);
    assert!(size_of::<Preset>() <= 160, "{}", size_of::<Preset>());
}

/// Every shipped theme is
/// legible, in both modes (a dark-only preset is checked again as the
/// light mode's fallback).
#[test]
fn every_preset_is_legible_in_both_modes() {
    /// What is checked, how to pick (text, background), the minimum ratio.
    type Pair = (&'static str, fn(&Roles) -> (Rgb, Rgb), f32);
    let pairs: [Pair; 15] = [
        ("fg on bar_bg", |r| (r.fg, r.bar_bg), 4.5),
        ("fg on popup_bg", |r| (r.fg, r.popup_bg), 4.5),
        ("on_accent on accent_container", |r| (r.on_accent, r.accent_container), 4.5),
        ("fg_dim on bar_bg", |r| (r.fg_dim, r.bar_bg), 3.0),
        ("ok on bar_bg", |r| (r.ok, r.bar_bg), 3.0),
        ("warn on bar_bg", |r| (r.warn, r.bar_bg), 3.0),
        ("error on bar_bg", |r| (r.error, r.bar_bg), 3.0),
        ("urgent on bar_bg", |r| (r.urgent, r.bar_bg), 3.0),
        ("red on bar_bg", |r| (r.hues.red, r.bar_bg), 3.0),
        ("orange on bar_bg", |r| (r.hues.orange, r.bar_bg), 3.0),
        ("yellow on bar_bg", |r| (r.hues.yellow, r.bar_bg), 3.0),
        ("green on bar_bg", |r| (r.hues.green, r.bar_bg), 3.0),
        ("cyan on bar_bg", |r| (r.hues.cyan, r.bar_bg), 3.0),
        ("blue on bar_bg", |r| (r.hues.blue, r.bar_bg), 3.0),
        ("purple on bar_bg", |r| (r.hues.purple, r.bar_bg), 3.0),
    ];
    let mut failures = Vec::new();
    let mut checked = 0;
    for p in PRESETS {
        for (mode, roles) in [("dark", p.dark), ("light", p.light.unwrap_or(p.dark))] {
            for (what, pick, min) in &pairs {
                let (text, bg) = pick(&roles);
                let r = ratio(text, bg);
                checked += 1;
                if r < *min {
                    failures.push(format!("{} {mode}: {what} = {r:.2} < {min}", p.name));
                }
            }
        }
    }
    assert_eq!(checked, 15 * 2 * 15);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// `fg` stays legible on the two block fills (shapes delivery): `raised` (a visible workspace
/// inside a block, powerline's alternate blocks) and `pill_bg`, at 3.5:1 in every preset half
/// (2026-10-08). Every ratio is printed (`--nocapture`), the worst pair first in a failure.
#[test]
fn fg_is_legible_on_raised_and_pill_bg() {
    const MIN: f32 = 3.5;
    let mut all = Vec::new();
    for p in PRESETS {
        for (mode, roles) in std::iter::once(("dark", p.dark)).chain(p.light.map(|l| ("light", l))) {
            for (what, bg) in [("raised", roles.raised), ("pill_bg", roles.pill_bg)] {
                all.push((ratio(roles.fg, bg), format!("{} {mode}: fg on {what}", p.name)));
            }
        }
    }
    assert_eq!(all.len(), 27 * 2);
    for (r, what) in &all {
        println!("{what} = {r:.2}");
    }
    let mut failures: Vec<_> = all.iter().filter(|(r, _)| *r < MIN).collect();
    failures.sort_by(|a, b| a.0.total_cmp(&b.0));
    let worst = failures.first().map(|(r, what)| format!("worst: {what} = {r:.2} < {MIN}"));
    assert!(failures.is_empty(), "{worst:?}\n{failures:#?}");
}

/// The six presets of alpheus's own design also keep secondary text and every module hue at 3:1 on
/// the cells they sit on: `fg_dim` and the seven hues on `pill_bg`, `fg_dim` on `raised`.
/// Every ratio is printed, the worst first in a failure.
#[test]
fn the_new_presets_pass_the_extra_ratios() {
    const MIN: f32 = 3.0;
    let mut all = Vec::new();
    for p in PRESETS.iter().filter(|p| matches!(p.name, "ember" | "glacier" | "ink" | "hicon" | "sorbet" | "phosphor")) {
        for (mode, r) in std::iter::once(("dark", p.dark)).chain(p.light.map(|l| ("light", l))) {
            let hues = [
                ("red", r.hues.red),
                ("orange", r.hues.orange),
                ("yellow", r.hues.yellow),
                ("green", r.hues.green),
                ("cyan", r.hues.cyan),
                ("blue", r.hues.blue),
                ("purple", r.hues.purple),
            ];
            all.push((ratio(r.fg_dim, r.pill_bg), format!("{} {mode}: fg_dim on pill_bg", p.name)));
            all.push((ratio(r.fg_dim, r.raised), format!("{} {mode}: fg_dim on raised", p.name)));
            for (hue, c) in hues {
                all.push((ratio(c, r.pill_bg), format!("{} {mode}: {hue} on pill_bg", p.name)));
            }
        }
    }
    assert_eq!(all.len(), 11 * 9);
    for (r, what) in &all {
        println!("{what} = {r:.2}");
    }
    let mut failures: Vec<_> = all.iter().filter(|(r, _)| *r < MIN).collect();
    failures.sort_by(|a, b| a.0.total_cmp(&b.0));
    let worst = failures.first().map(|(r, what)| format!("worst: {what} = {r:.2} < {MIN}"));
    assert!(failures.is_empty(), "{worst:?}\n{failures:#?}");
}

/// The text on an accent fill reads on every hue and on `warn` (a dark-only
/// family is checked once).
#[test]
fn on_accent_is_legible_on_every_hue() {
    const MIN: f32 = 3.0;
    let mut all = Vec::new();
    for p in PRESETS {
        for (mode, r) in std::iter::once(("dark", p.dark)).chain(p.light.map(|l| ("light", l))) {
            let fills = [
                ("red", r.hues.red),
                ("orange", r.hues.orange),
                ("yellow", r.hues.yellow),
                ("green", r.hues.green),
                ("cyan", r.hues.cyan),
                ("blue", r.hues.blue),
                ("purple", r.hues.purple),
                ("warn", r.warn),
            ];
            for (what, fill) in fills {
                all.push((ratio(r.on_accent, fill), format!("{} {mode}: on_accent on {what}", p.name)));
            }
        }
    }
    assert_eq!(all.len(), 27 * 8);
    for (r, what) in &all {
        println!("{what} = {r:.2}");
    }
    let mut failures: Vec<_> = all.iter().filter(|(r, _)| *r < MIN).collect();
    failures.sort_by(|a, b| a.0.total_cmp(&b.0));
    let worst = failures.first().map(|(r, what)| format!("worst: {what} = {r:.2} < {MIN}"));
    assert!(failures.is_empty(), "{worst:?}\n{failures:#?}");
}
