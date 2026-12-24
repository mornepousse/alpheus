//! The colour file, the roles, the hues and the hex form: what is read, refused and derived.

use crate::theme::color_file::parse_colors;
use crate::theme::hues::HUE_NAMES;
use crate::theme::mode::Mode;
use crate::theme::rgb::{Rgb, parse_hex};
use crate::theme::roles::{ROLE_NAMES, Roles};

const VALID: &str = "bg = \"#101010\"\nfg = \"#eeeeee\"\naccent = \"#ff8800\"\nmuted = \"#777777\"\nsurface = \"#202020\"\nerror = \"#ff0000\"\nok = \"#00ff00\"\n";
const LEGACY_NAMES: [&str; 7] = ["bg", "fg", "accent", "muted", "surface", "error", "ok"];
const VALID_LIGHT: &str = "bg = \"#f0f0f0\"\nfg = \"#202020\"\naccent = \"#8800ff\"\nmuted = \"#666666\"\nsurface = \"#e0e0e0\"\nerror = \"#cc0000\"\nok = \"#008800\"\n";

/// The i-th role's colour in `sixteen`: all distinct.
fn nth(i: usize) -> Rgb {
    Rgb((i * 16) as u8, i as u8, 200)
}

/// A 16-role file, role i = nth(i), without `skip`.
fn sixteen(skip: Option<&str>) -> String {
    ROLE_NAMES
        .iter()
        .enumerate()
        .filter(|(_, n)| Some(**n) != skip)
        .map(|(i, n)| {
            let Rgb(r, g, b) = nth(i);
            format!("{n} = \"#{r:02x}{g:02x}{b:02x}\"\n")
        })
        .collect()
}

/// Hue i = nth(20 + i): distinct from every role of `nth`.
fn hue_lines(skip: Option<&str>) -> String {
    HUE_NAMES
        .iter()
        .enumerate()
        .filter(|(_, n)| Some(**n) != skip)
        .map(|(i, n)| {
            let Rgb(r, g, b) = nth(20 + i);
            format!("{n} = \"#{r:02x}{g:02x}{b:02x}\"\n")
        })
        .collect()
}

// ---- kept from the 7-colour palette ----

#[test]
fn hex() {
    assert_eq!(parse_hex("#1e1e2e"), Some(Rgb(30, 30, 46)));
    assert_eq!(parse_hex("1e1e2e"), None);
    assert_eq!(parse_hex("#zzzzzz"), None);
    assert_eq!(parse_hex("#12345"), None);
    assert_eq!(parse_hex("#aééa"), None); // 6 non-ASCII bytes: no cut in the middle of « é »
}

// ---- 16 roles ----

#[test]
fn role_names_cover_every_field_once_in_order() {
    let mut r = Roles::default();
    for (i, n) in ROLE_NAMES.iter().enumerate() {
        *r.slot(n).unwrap() = nth(i);
    }
    let fields = [
        r.bar_bg,
        r.pill_bg,
        r.popup_bg,
        r.raised,
        r.selection,
        r.fg,
        r.fg_dim,
        r.on_accent,
        r.accent,
        r.accent_container,
        r.accent2,
        r.accent2_container,
        r.ok,
        r.warn,
        r.error,
        r.urgent,
    ];
    assert_eq!(fields, std::array::from_fn::<Rgb, 16, _>(nth));
    assert!(r.slot("bg").is_none());
    assert!(r.slot("border").is_none());
}

#[test]
fn a_sixteen_role_file_is_read_as_is_in_both_modes() {
    let text = format!("{}{}", sixteen(None), hue_lines(None));
    let mut r = parse_colors(&text, Mode::Dark).unwrap();
    for (i, n) in ROLE_NAMES.iter().enumerate() {
        assert_eq!(*r.slot(n).unwrap(), nth(i), "{n}");
    }
    assert_eq!(parse_colors(&text, Mode::Light), Ok(r));
    // Without hues, the roles are the same and only the derived hues follow the mode.
    let (d, l) = (parse_colors(&sixteen(None), Mode::Dark).unwrap(), parse_colors(&sixteen(None), Mode::Light).unwrap());
    assert_eq!((d.accent, d.urgent), (l.accent, l.urgent));
    assert_ne!(d.hues, l.hues);
}

#[test]
fn a_sixteen_role_file_missing_or_breaking_a_role_is_an_error() {
    let e = parse_colors(&sixteen(Some("urgent")), Mode::Dark).unwrap_err();
    assert!(e.contains("urgent"), "{e}");
    // nth(15) = #f00fc8.
    let e = parse_colors(&sixteen(None).replace("#f00fc8", "red"), Mode::Dark).unwrap_err();
    assert!(e.contains("urgent") && e.contains("red"), "{e}");
}

/// The retired 7-key file is refused as any file with roles missing, in either mode.
#[test]
fn the_seven_key_file_is_refused_with_a_missing_role() {
    for (text, mode) in [(VALID, Mode::Dark), (VALID_LIGHT, Mode::Light)] {
        let e = parse_colors(text, mode).unwrap_err();
        assert!(e.contains("missing role") && e.contains("bar_bg"), "{e}");
        let e = parse_colors(&format!("{text}{}", hue_lines(None)), mode).unwrap_err();
        assert!(e.contains("missing role"), "{e}");
    }
    // Four of the seven names (`fg accent error ok`) are also roles: a 16-role file is unaffected.
    assert_eq!(LEGACY_NAMES.iter().filter(|n| ROLE_NAMES.contains(n)).count(), 4);
    assert!(parse_colors(&sixteen(None), Mode::Dark).is_ok());
}

#[test]
fn invalid_values_are_errors() {
    let e = parse_colors(&sixteen(None).replace("\"#8008c8\"", "3"), Mode::Dark).unwrap_err();
    assert!(e.contains("accent"), "{e}");
    let e = parse_colors(&sixteen(None).replace("#8008c8", "#8008"), Mode::Dark).unwrap_err();
    assert!(e.contains("accent") && e.contains("#8008"), "{e}");
    let e = parse_colors("bar_bg = \"#101010\"\n", Mode::Dark).unwrap_err();
    assert!(e.contains("pill_bg"), "{e}");
    assert!(parse_colors("bg = ", Mode::Dark).is_err());
}

#[test]
fn unknown_keys_are_ignored() {
    assert_eq!(parse_colors(&format!("{}comment = 1\n", sixteen(None)), Mode::Dark), parse_colors(&sixteen(None), Mode::Dark));
}

#[test]
fn the_border_is_fg_dim_at_40_percent_rounded() {
    let r = Roles { fg_dim: Rgb(200, 100, 0), ..Roles::default() };
    assert_eq!(r.border_over(Rgb(0, 0, 0)), Rgb(80, 40, 0));
    assert_eq!(r.border_over(Rgb(255, 255, 255)), Rgb(233, 193, 153));
    assert_eq!(r.border_over(r.fg_dim), r.fg_dim);
    let r = Roles { fg_dim: Rgb(2, 5, 255), ..Roles::default() };
    assert_eq!(r.border_over(Rgb(0, 0, 0)), Rgb(1, 2, 102)); // 0.8 → 1, 2.0 → 2, 102.0 → 102
}

#[test]
fn default_roles_are_catppuccin_mocha() {
    let r = Roles::default();
    assert_eq!(r.bar_bg, Rgb(0x18, 0x18, 0x25)); // Mantle
    assert_eq!(r.popup_bg, Rgb(0x1e, 0x1e, 0x2e)); // Base
    assert_eq!(r.fg, Rgb(0xcd, 0xd6, 0xf4)); // Text
    assert_eq!(r.accent, Rgb(0xcb, 0xa6, 0xf7)); // Mauve
}

// ---- seven hues ----

#[test]
fn hue_names_cover_every_field_once_in_order() {
    let mut h = Roles::default().hues;
    for (i, n) in HUE_NAMES.iter().enumerate() {
        *h.slot(n).unwrap() = nth(i);
    }
    let fields = [h.red, h.orange, h.yellow, h.green, h.cyan, h.blue, h.purple];
    assert_eq!(fields, std::array::from_fn::<Rgb, 7, _>(nth));
    assert!(h.slot("accent").is_none());
    assert!(h.slot("magenta").is_none());
}

#[test]
fn hues_in_a_sixteen_role_file_are_read_as_is() {
    let want = |r: &Roles| {
        std::array::from_fn::<Rgb, 7, _>(|i| nth(20 + i))
            == [r.hues.red, r.hues.orange, r.hues.yellow, r.hues.green, r.hues.cyan, r.hues.blue, r.hues.purple]
    };
    for mode in [Mode::Dark, Mode::Light] {
        assert!(want(&parse_colors(&format!("{}{}", sixteen(None), hue_lines(None)), mode).unwrap()));
    }
}

#[test]
fn missing_hues_are_the_catppuccin_reference_mixed_30_percent_toward_the_accent() {
    // The same for a 16-role file without hues (accent = nth(8) = #8008c8), in dark: Mocha blue #89b4fa.
    let r = parse_colors(&sixteen(None), Mode::Dark).unwrap();
    assert_eq!(
        r.hues.blue,
        Rgb(((137 * 70 + 128 * 30 + 50) / 100) as u8, ((180 * 70 + 8 * 30 + 50) / 100) as u8, ((250 * 70 + 200 * 30 + 50) / 100) as u8)
    );
    // One present hue is kept while the others are derived: Mocha red #f38ba8 toward #8008c8:
    // (243*70 + 128*30 + 50) / 100 = 209, (139*70 + 8*30 + 50) / 100 = 100, (168*70 + 200*30 + 50) / 100 = 178.
    let r = parse_colors(&format!("{}green = \"#010203\"\n", sixteen(None)), Mode::Dark).unwrap();
    assert_eq!((r.hues.green, r.hues.red), (Rgb(1, 2, 3), Rgb(209, 100, 178)));
}

#[test]
fn a_missing_light_hue_starts_from_the_darkened_reference() {
    // Latte's raw orange #fe640b is 2.45:1 on a light bar; the reference is the darkened #e0580a. Toward the
    // accent #8008c8: (224*70 + 128*30 + 50) / 100 = 195, (88*70 + 8*30 + 50) / 100 = 64, (10*70 + 200*30 + 50) / 100 = 67.
    let r = parse_colors(&sixteen(None), Mode::Light).unwrap();
    assert_eq!(r.hues.orange, Rgb(195, 64, 67));
}

#[test]
fn an_invalid_hue_is_an_error_naming_the_key() {
    let e = parse_colors(&format!("{}blue = \"nope\"\n", sixteen(None)), Mode::Dark).unwrap_err();
    assert!(e.contains("blue") && e.contains("nope"), "{e}");
    let e = parse_colors(&format!("{}{}", sixteen(None), "cyan = 3\n"), Mode::Dark).unwrap_err();
    assert!(e.contains("cyan"), "{e}");
    let e = parse_colors(&format!("{}{}", sixteen(None), hue_lines(None).replace("#", "")), Mode::Dark).unwrap_err();
    assert!(e.contains("red"), "{e}");
}
