//! The tests of `reload.rs`.

use crate::watch::reload::{colours_name, fresh, reload_settings, repaint_needed, shape_change};
use alpheus_common::theme::mode::Mode;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::mode_setting::ModeSetting;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::resolved::resolve_dir;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_common::theme::settings::{DARK_FILE, THEME_FILE};
use std::fmt::Write as _;
use std::path::PathBuf;

#[test]
fn a_reload_repaints_when_only_the_module_colours_changed() {
    let r = Roles::default();
    assert!(!repaint_needed(&r, &r, false), "nothing changed: no repaint");
    assert!(repaint_needed(&r, &r, true), "equal roles, other module colours: repaint");
    let other = Roles { fg: alpheus_common::theme::rgb::Rgb(1, 2, 3), ..Roles::default() };
    assert!(repaint_needed(&other, &r, false), "other roles: repaint");
    assert_eq!(
        [ModuleColors::None, ModuleColors::Icons, ModuleColors::Full, ModuleColors::Pills].map(colours_name),
        ["none", "icons", "full", "pills"]
    );
}

fn shaped(style: BarStyle, opacity: f32, module_colors: ModuleColors) -> ThemeSettings {
    ThemeSettings { style, opacity, module_colors, ..ThemeSettings::default() }
}

#[test]
fn a_reload_restyles_on_a_new_style_opacity_or_module_colours() {
    let flat = shaped(BarStyle::Flat, 0.8, ModuleColors::Icons);
    let same = shape_change(&flat, &flat.clone());
    assert_eq!((same.repaint, same.placement, same.note.as_str()), (false, false, ""), "nothing changed");
    let c = shape_change(&flat, &shaped(BarStyle::Islands, 0.8, ModuleColors::Icons));
    assert_eq!((c.repaint, c.placement, c.note.as_str()), (true, false, ", style islands"));
    let c = shape_change(&flat, &shaped(BarStyle::Flat, 0.8, ModuleColors::Pills));
    assert_eq!((c.repaint, c.placement, c.note.as_str()), (true, false, ", module colours pills"));
    for style in [BarStyle::Ghost, BarStyle::Scrim, BarStyle::Veil] {
        let before = shaped(style, 0.8, ModuleColors::Icons);
        let c = shape_change(&before, &shaped(style, 0.5, ModuleColors::Icons));
        assert_eq!((c.repaint, c.placement, c.note.as_str()), (true, false, ", opacity 0.5"), "{style:?}");
    }
    let c = shape_change(&flat, &shaped(BarStyle::Flat, 0.5, ModuleColors::Icons));
    assert_eq!((c.repaint, c.note.as_str()), (false, ""), "outside ghost the opacity changes no pixel");
    let c = shape_change(&flat, &shaped(BarStyle::Ghost, 0.5, ModuleColors::Full));
    assert_eq!(c.note, ", module colours full, style ghost, opacity 0.5", "every change, in a fixed order");
}

#[test]
fn only_a_switch_to_or_from_a_floating_placement_reconfigures_the_surfaces() {
    use BarStyle::*;
    let s = |style| shaped(style, 0.8, ModuleColors::Icons);
    assert!(shape_change(&s(Flat), &s(Floating)).placement, "flat -> floating");
    assert!(shape_change(&s(Floating), &s(Islands)).placement, "floating -> islands");
    for (a, b) in [(Flat, Islands), (Islands, Powerline), (Floating, Floating), (Floating, Ghost), (Gradient, Stripe)] {
        assert!(!shape_change(&s(a), &s(b)).placement, "{a:?} -> {b:?} keeps the placement");
    }
    // Ghost floats, and raised's surface is taller by its deeper shadow.
    for (a, b) in [(Underline, Ghost), (Ghost, Flat), (Floating, Raised), (Raised, Fade)] {
        assert!(shape_change(&s(a), &s(b)).placement, "{a:?} -> {b:?} changes the placement");
    }
}

/// An editor that truncates theme.toml before writing it hands a reload an empty file: the
/// settings in effect stay (a floating bar never flips to flat and back, closing a popup), and
/// the next real file applies. A missing theme.toml is not empty: its defaults apply.
#[test]
fn an_empty_theme_toml_during_a_reload_keeps_the_settings() {
    let dir = temp("blank");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(THEME_FILE);
    let floating = ThemeSettings { style: BarStyle::Floating, ..ThemeSettings::default() };
    for blank in ["", " \n\t\n"] {
        std::fs::write(&path, blank).unwrap();
        let r = reload_settings(&dir, &ThemeSaved::default(), &floating, || None);
        assert_eq!((r.settings.style, r.kept), (BarStyle::Floating, true), "{blank:?}: kept");
    }
    std::fs::write(&path, "style = \"islands\"\n").unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &floating, || None);
    assert_eq!((r.settings.style, r.kept), (BarStyle::Islands, false), "a real file applies");
    std::fs::remove_file(&path).unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &floating, || None);
    assert_eq!((r.settings.style, r.kept), (BarStyle::Calm, false), "no file: the defaults apply");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An empty theme.toml keeps the settings in effect, but a key saved from the control center still
/// applies over them.
#[test]
fn a_saved_key_applies_while_theme_toml_is_empty() {
    let dir = temp("blank-saved");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    let floating = ThemeSettings { style: BarStyle::Floating, ..ThemeSettings::default() };
    let saved = ThemeSaved::from_table("opacity = 0.5\n".parse().unwrap());
    let r = reload_settings(&dir, &saved, &floating, || None);
    assert_eq!((r.settings.opacity, r.settings.style), (0.5, BarStyle::Floating), "the saved key lands, the style stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A wallpaper colour file of the 16 roles whose `bar_bg` is `bg`.
fn colours(bg: &str) -> String {
    let rest = [
        ("pill_bg", "#203040"),
        ("popup_bg", "#203040"),
        ("raised", "#344454"),
        ("selection", "#485868"),
        ("fg", "#e0e0e0"),
        ("fg_dim", "#808080"),
        ("on_accent", "#102030"),
        ("accent", "#ffaa00"),
        ("accent_container", "#ffaa00"),
        ("accent2", "#55ff55"),
        ("accent2_container", "#55ff55"),
        ("ok", "#55ff55"),
        ("warn", "#ffb000"),
        ("error", "#ff5555"),
        ("urgent", "#ff5555"),
    ];
    let mut text = format!("bar_bg = \"{bg}\"\n");
    for (name, colour) in rest {
        let _ = writeln!(text, "{name} = \"{colour}\"");
    }
    text
}

/// An empty theme.toml left on purpose (the defaults) keeps only the settings: the colour files
/// are read again (matugen's next wallpaper repaints), and nothing worth a line is kept when the
/// settings in effect are what an empty file means (startup's catch-up resolve logs nothing).
#[test]
fn an_empty_theme_toml_still_reads_the_colour_files() {
    let dir = temp("blank-colours");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    std::fs::write(dir.join(DARK_FILE), colours("#102030")).unwrap();
    // What startup resolved: an empty file with a colors.toml is the wallpaper.
    let (startup, _) = resolve_dir(&dir, &ThemeSaved::default(), || None);
    let r = reload_settings(&dir, &ThemeSaved::default(), &startup, || None);
    assert_eq!(r.resolved.roles.bar_bg, alpheus_common::theme::rgb::Rgb(0x10, 0x20, 0x30));
    assert!(!r.kept, "the settings in effect are the empty file's: nothing to say");
    std::fs::write(dir.join(DARK_FILE), colours("#405060")).unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &startup, || None);
    assert_eq!(r.resolved.roles.bar_bg, alpheus_common::theme::rgb::Rgb(0x40, 0x50, 0x60), "the new wallpaper");
    assert_eq!(r.settings, startup);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A hand edit of theme.toml (or its truncation mid-save) never lifts the saved values: they are
/// laid over what the file says at every reload, as at start.
#[test]
fn a_hand_edit_of_theme_toml_keeps_the_saved_values_on_top() {
    let dir = temp("saved-on-top");
    std::fs::create_dir_all(&dir).unwrap();
    let saved = ThemeSaved::from_table("mode = \"light\"\nopacity = 0.5\n".parse().unwrap());
    std::fs::write(dir.join(THEME_FILE), "mode = \"dark\"\nstyle = \"islands\"\n").unwrap();
    let (startup, _) = resolve_dir(&dir, &saved, || None);
    assert_eq!((startup.mode, startup.opacity), (ModeSetting::Light, 0.5));
    std::fs::write(dir.join(THEME_FILE), "mode = \"dark\"\nstyle = \"powerline\"\nopacity = 0.9\n").unwrap();
    let r = reload_settings(&dir, &saved, &startup, || None);
    assert_eq!((r.settings.mode, r.settings.opacity), (ModeSetting::Light, 0.5), "the saved values stay on top");
    assert_eq!(r.settings.style.name(), "powerline", "the file's other keys follow its edit");
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    let r = reload_settings(&dir, &saved, &r.settings, || None);
    assert_eq!(r.settings.mode, ModeSetting::Light, "an emptied file keeps the settings in effect, the saved ones with them");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A refused colour file (the 7-key form of 0.4.5 and before) is warned of once at the start; the
/// reload that follows sees the same line and logs nothing (`theme_changed` logs `fresh` lines only).
#[test]
fn a_refused_colour_file_warns_at_start_and_not_on_a_reload() {
    let dir = temp("refused-reload");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "theme = \"wallpaper\"\n").unwrap();
    std::fs::write(
        dir.join(DARK_FILE),
        "bg = \"#102030\"\nfg = \"#e0e0e0\"\naccent = \"#ffaa00\"\nmuted = \"#808080\"\nsurface = \"#203040\"\nerror = \"#ff5555\"\nok = \"#55ff55\"\n",
    )
    .unwrap();
    let (startup, resolved) = resolve_dir(&dir, &ThemeSaved::default(), || None);
    let at_start = resolved.lines();
    assert!(at_start.len() == 1 && at_start[0].contains("missing role"), "one line at the start: {at_start:?}");
    let r = reload_settings(&dir, &ThemeSaved::default(), &startup, || None);
    let now = r.resolved.lines();
    assert_eq!(fresh(&at_start, &now).count(), 0, "the reload logs nothing new: {now:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The portal's word still applies under an empty theme.toml in mode auto (its default).
#[test]
fn an_empty_theme_toml_still_follows_the_portal() {
    use alpheus_common::theme::presets::preset;
    let dir = temp("blank-portal");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    let auto = ThemeSettings::default();
    let catppuccin = preset("catppuccin").unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &auto, || Some(Mode::Light));
    assert_eq!(r.resolved.roles, catppuccin.light.unwrap(), "light");
    let r = reload_settings(&dir, &ThemeSaved::default(), &auto, || Some(Mode::Dark));
    assert_eq!(r.resolved.roles, catppuccin.dark, "dark");
    let dark = ThemeSettings { mode: ModeSetting::Dark, ..auto };
    let r = reload_settings(&dir, &ThemeSaved::default(), &dark, || panic!("a fixed mode never asks"));
    assert_eq!(r.resolved.roles, catppuccin.dark);
    let _ = std::fs::remove_dir_all(&dir);
}

pub(in crate::watch) fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-watch-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn a_reload_logs_only_new_warnings() {
    let before = vec!["a".to_string(), "b".to_string()];
    let now = vec!["b".to_string(), "c".to_string()];
    assert_eq!(fresh(&before, &now).collect::<Vec<_>>(), [&"c".to_string()]);
    assert_eq!(fresh(&now, &now).count(), 0, "the same warnings again: nothing");
}

#[test]
fn a_placement_change_is_noticed_between_any_two_styles() {
    use alpheus_bar::layout::placement::Placement;
    for a in BarStyle::ALL {
        for b in BarStyle::ALL {
            let (sa, sb) = (shaped(a, 0.8, ModuleColors::Icons), shaped(b, 0.8, ModuleColors::Icons));
            let differ = Placement::for_style(a, 30) != Placement::for_style(b, 30);
            assert_eq!(shape_change(&sa, &sb).placement, differ, "{a:?} -> {b:?}");
        }
    }
}
