//! Tests of the control center's theme (`theme.rs`): every role taken from the shared roles, the
//! shape of each style, loading from a config directory and the mode file, and `ink`.

use std::path::Path;

use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use ratatui::style::{Color, Modifier, Style};

use super::super::shape::Shape;
use super::super::theme::*;
use alpheus_common::temp_path::TempPath;
use alpheus_common::theme::mode_file::mode_path;
use alpheus_common::theme::presets::preset;

/// `Theme::load` with nothing saved.
fn load(dir: &Path, runtime: Option<&Path>) -> (Theme, Vec<String>) {
    Theme::load(dir, runtime, &ThemeSaved::default())
}

/// A fresh config directory holding `files`.
fn dir(name: &str, files: &[(&str, &str)]) -> TempPath {
    let d = TempPath::dir(&format!("tui-theme-{name}"));
    for (f, text) in files {
        std::fs::write(d.join(f), text).unwrap();
    }
    d
}

/// A fresh runtime directory (as $XDG_RUNTIME_DIR) whose mode file holds `text`; None: no file.
fn runtime(name: &str, text: Option<&str>) -> TempPath {
    let r = TempPath::dir(&format!("tui-run-{name}"));
    if let Some(t) = text {
        let p = mode_path(&r);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    r
}

fn rgb(c: Rgb) -> Color {
    Color::Rgb(c.0, c.1, c.2)
}

/// A 16-role colour file.
const SIXTEEN: &str = "bar_bg = \"#102030\"\npill_bg = \"#182432\"\npopup_bg = \"#202834\"\nraised = \"#282c36\"\nselection = \"#303038\"\nfg = \"#38343a\"\nfg_dim = \"#40383c\"\non_accent = \"#483c3e\"\naccent = \"#504040\"\naccent_container = \"#584442\"\naccent2 = \"#604844\"\naccent2_container = \"#684c46\"\nok = \"#705048\"\nwarn = \"#78544a\"\nerror = \"#80584c\"\nurgent = \"#885c4e\"\n";

/// The retired 7-key file.
const LEGACY: &str = "bg = \"#101010\"\nfg = \"#eeeeee\"\naccent = \"#ff8800\"\nmuted = \"#777777\"\nsurface = \"#202020\"\nerror = \"#ff0000\"\nok = \"#00ff00\"\n";

#[test]
fn ink_keeps_a_hue_that_reads_and_falls_back_to_fg() {
    let th = Theme::default();
    let (black, white, grey) = (Color::Rgb(0, 0, 0), Color::Rgb(255, 255, 255), Color::Rgb(120, 120, 120));
    assert_eq!(th.ink(white, black, 3.0), white, "21:1 stays");
    assert_eq!(th.ink(grey, grey, 3.0), th.fg, "1:1 falls back");
    assert_eq!(th.ink(grey, white, 4.5), th.fg, "4.5 asked, about 4:1 given");
    assert_eq!(th.ink(grey, white, 3.0), grey, "3 asked, about 4:1 given");
    assert_eq!(th.ink(Color::Reset, white, 3.0), Color::Reset);
}

#[test]
fn every_field_takes_its_role() {
    let r = Roles::default();
    let t = Theme::from(r);
    assert_eq!(
        [t.bg, t.fg, t.muted, t.surface, t.accent, t.selection, t.on_accent, t.accent_container, t.error, t.ok],
        [r.bar_bg, r.fg, r.fg_dim, r.popup_bg, r.accent, r.selection, r.on_accent, r.accent_container, r.error, r.ok].map(rgb)
    );
    assert_eq!(
        [t.warn, t.raised, t.pill, t.accent2, t.red, t.orange, t.yellow, t.green, t.cyan, t.blue, t.purple],
        [
            r.warn,
            r.raised,
            r.pill_bg,
            r.accent2,
            r.hues.red,
            r.hues.orange,
            r.hues.yellow,
            r.hues.green,
            r.hues.cyan,
            r.hues.blue,
            r.hues.purple
        ]
        .map(rgb)
    );
    assert_eq!(t.shape, Shape::Flat);
    let other = Roles { selection: Rgb(1, 2, 3), raised: Rgb(4, 5, 6), ..r };
    assert_eq!(Theme::from(other).selection, Color::Rgb(1, 2, 3));
    assert_eq!(Theme::from(other).raised, Color::Rgb(4, 5, 6));
    assert_eq!(Theme::default(), Theme::from(Roles::default()));
}

#[test]
fn load_reads_the_style() {
    let (t, w) = load(&dir("style-pl", &[("theme.toml", "style = \"powerline\"\nmode = \"dark\"\n")]), None);
    assert_eq!(t.shape, Shape::Arrow);
    assert_eq!(w, Vec::<String>::new());
    let plain = Theme::from(preset("catppuccin").unwrap().dark);
    assert_eq!(Theme { shape: Shape::Flat, ..t }, plain, "the colours are the preset's");
    let (none, _) = load(&dir("style-none", &[]), None);
    assert_eq!(none.shape, Shape::Flat);
    assert_eq!(none, plain);
}

#[test]
fn no_file_is_catppuccin_dark() {
    let dark = Theme::from(preset("catppuccin").unwrap().dark);
    assert_eq!(load(&dir("none", &[]), None), (dark, vec![]), "XDG_RUNTIME_DIR unset: dark");
    let (t, w) = load(&dir("none-run", &[]), Some(&runtime("none", None)));
    assert_eq!((t, w), (dark, vec![]), "no mode file (the daemon is not running): dark");
}

#[test]
fn auto_follows_the_daemons_mode_file() {
    let light = Theme::from(preset("catppuccin").unwrap().light.unwrap());
    let dark = Theme::from(preset("catppuccin").unwrap().dark);
    assert_eq!(load(&dir("auto-light", &[]), Some(&runtime("light", Some("light\n")))).0, light);
    assert_eq!(load(&dir("auto-dark", &[]), Some(&runtime("dark", Some("dark\n")))).0, dark);
    assert_eq!(load(&dir("auto-other", &[]), Some(&runtime("other", Some("bright")))).0, dark, "anything else: dark");
}

#[test]
fn a_fixed_mode_ignores_the_mode_file() {
    let (t, w) = load(&dir("fixed-dark", &[("theme.toml", "mode = \"dark\"\n")]), Some(&runtime("fixed-l", Some("light\n"))));
    assert_eq!((t, w), (Theme::from(preset("catppuccin").unwrap().dark), vec![]));
    let (t, _) = load(&dir("fixed-light", &[("theme.toml", "mode = \"light\"\n")]), Some(&runtime("fixed-d", Some("dark\n"))));
    assert_eq!(t, Theme::from(preset("catppuccin").unwrap().light.unwrap()));
}

#[test]
fn a_preset_by_name() {
    let (t, w) = load(&dir("tokyo", &[("theme.toml", "theme = \"tokyo-night\"\nmode = \"dark\"\n")]), None);
    assert_eq!((t, w), (Theme::from(preset("tokyo-night").unwrap().dark), vec![]));
}

/// The 7-key colors.toml of 0.4.5 and before is refused as a colour file with roles missing: the
/// status line says so and the TUI wears the default theme, in wallpaper mode or with the file alone.
#[test]
fn a_seven_key_colors_toml_is_refused_and_the_default_theme_is_worn() {
    let default = Theme::from(preset("catppuccin").unwrap().dark);
    let d = dir("legacy", &[("theme.toml", "theme = \"wallpaper\"\nmode = \"dark\"\n"), ("colors.toml", LEGACY)]);
    let (t, w) = load(&d, None);
    assert!(w.len() == 1 && w[0].starts_with("invalid colors.toml: missing role"), "{w:?}");
    assert_eq!(t, default, "the file's colours are not worn");
    let (t, w) = load(&dir("colors-alone", &[("colors.toml", LEGACY)]), None);
    assert!(w.len() == 1 && w[0].contains("missing role"), "{w:?}");
    assert_eq!(t, default);
}

#[test]
fn an_unknown_theme_warns_and_falls_back() {
    let (t, w) = load(&dir("unknown", &[("theme.toml", "theme = \"nosuch\"\nmode = \"dark\"\n")]), None);
    assert_eq!(t, Theme::from(preset("catppuccin").unwrap().dark));
    assert!(!w.is_empty(), "one line for the status bar");
}

#[test]
fn an_unreadable_theme_toml_warns_and_falls_back() {
    let d = dir("unreadable", &[]);
    std::fs::create_dir_all(d.join("theme.toml")).unwrap(); // a directory: unreadable as text
    let (t, w) = load(&d, None);
    assert_eq!(t, Theme::default());
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("theme.toml unreadable:"), "{w:?}");
}

#[test]
fn selection_and_filled_styles() {
    let t = Theme::default();
    assert_eq!(t.selected(), Style::default().fg(t.fg).bg(t.selection).add_modifier(Modifier::BOLD));
    assert_eq!(t.filled(), Style::default().fg(t.on_accent).bg(t.accent_container).add_modifier(Modifier::BOLD));
}

/// The status bar shows faults only: the informational lines (no light file, a preset with no
/// light variant) are the daemon's to log, once, not the TUI's on every Mod+A.
#[test]
fn informational_lines_stay_out_of_the_status_bar() {
    let light = runtime("info-light", Some("light\n"));
    let d = dir("info-wall", &[("theme.toml", "theme = \"wallpaper\"\n"), ("colors.toml", SIXTEEN)]);
    let (_, w) = load(&d, Some(&light));
    assert_eq!(w, Vec::<String>::new(), "no colors-light.toml: a note, not a fault");
    let d = dir("info-nord", &[("theme.toml", "theme = \"nord\"\n")]);
    let (_, w) = load(&d, Some(&light));
    assert_eq!(w, Vec::<String>::new(), "nord has no light variant: a note");
    let d = dir("info-bad", &[("theme.toml", "theme = \"nosuch\"\n")]);
    assert_eq!(load(&d, Some(&light)).1.len(), 1, "a real fault still shows");
}
