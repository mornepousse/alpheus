//! The whole file: its defaults, an unknown key, a refused value, the tooltips.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::panels::quick_config::QuickConfig;
use std::path::Path;

#[test]
fn absent_defaults_without_message() {
    let (c, w) = BarConfig::load(Path::new("/nonexistent/bar.toml"));
    assert_eq!((c, w), (BarConfig::default(), None));
    let d = BarConfig::default();
    assert_eq!((d.modules.first(), d.modules.last()), (Some(&ModuleId::Launcher), Some(&ModuleId::Power)));
    assert_eq!((d.height, d.font.size, d.font.fallback.as_slice()), (22, 14.0, ["DejaVu Sans Mono".to_string()].as_slice()));
    assert_eq!(d.workspaces.command.as_slice(), ["alpheus-wm", "workspace", "{workspace}", "{output}"]);
}

#[test]
fn every_setting_of_the_file_is_read() {
    let text = "modules = [\"clock\", \"workspaces\"]\nheight = 28\n[font]\nfamily = \"Fira Code\"\nfallback = [\"Noto Color Emoji\"]\n[clock]\nformat = \"%H:%M:%S\"\n[workspaces]\ncommand = [\"my-tool\", \"{workspace}\"]\n";
    let (c, w) = BarConfig::load(&file("ok", text));
    assert_eq!(w, None);
    assert_eq!(c.modules, vec![ModuleId::Clock, ModuleId::Workspaces]);
    assert_eq!((c.height, c.font.family.as_str(), c.font.size), (28, "Fira Code", 14.0));
    assert_eq!((c.clock.format.as_str(), c.clock.date.as_str()), ("%H:%M:%S", "%a %e %b"));
    assert_eq!(c.font.fallback, ["Noto Color Emoji"]);
    assert_eq!(c.workspaces.command.as_slice(), ["my-tool", "{workspace}"]);
}

#[test]
fn unknown_module_defaults_and_message() {
    let (c, w) = BarConfig::load(&file("unknown", "modules = [\"workspaces\", \"weather\"]\n"));
    assert_eq!(c, BarConfig::default());
    let w = w.unwrap();
    assert!(w.contains("bar.toml invalid") && w.contains("weather"), "{w}");
}

#[test]
fn a_refused_value_says_which_key_and_why() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("modules = [\"clock\", \"clock\"]").contains("duplicate"));
    assert!(err("[clock]\nformat = \"%Q\"").contains("clock.format"));
    assert!(err("[clock]\ndate = \"%\"").contains("clock.date"));
    assert!(err("[clock]\nformat = \"\"").contains("empty"));
    assert!(err("height = 4").contains("height"));
    assert!(err("[font]\nsize = 200.0").contains("font.size"));
    assert!(err("[font]\nfamily = \" \"").contains("font.family"));
    assert_eq!(err("[workspaces]\ncommand = []"), "a command is empty (expected: a list such as [program, argument]), line 2");
    assert!(BarConfig::from_text("size = 3").is_err(), "unknown key refused");
    assert_eq!(BarConfig::from_text("modules = []").unwrap().modules, vec![]);
}

// ---- [captures] ----

/// `[tray] tooltips` (the old spelling, retired in 0.4.5) is refused as any unknown key, whatever its
/// value and whatever the top-level key says.
#[test]
fn the_tray_tooltips_alias_is_refused_as_an_unknown_key() {
    for text in ["[tray]\ntooltips = false", "[tray]\ntooltips = true", "tooltips = false\n[tray]\ntooltips = true"] {
        let e = BarConfig::from_text(text).unwrap_err();
        assert!(e.contains("unknown field `tooltips`"), "{text:?}: {e}");
    }
}

#[test]
fn tooltips_false_turns_every_tooltip_off() {
    assert!(!BarConfig::from_text("tooltips = false").unwrap().tooltips);
    assert!(BarConfig::from_text("tooltips = true").unwrap().tooltips);
    assert!(BarConfig::from_text("").unwrap().tooltips);
}

#[test]
fn the_daemon_and_the_center_share_the_defaults() {
    let (q, s) = (QuickConfig::default(), alpheus_common::backends::power::session_commands::SessionCommands::default());
    assert_eq!(q.rfkill_dir, s.rfkill_dir);
    assert_eq!(q.kbd_backlight_dir, s.kbd_backlight_dir);
    assert_eq!((q.airplane, q.kbd_backlight), (s.airplane, s.kbd_backlight));
    assert_eq!(q.dnd_until_hm(), s.dnd_until);
    assert_eq!(BarConfig::default().power, s.power);
    assert_eq!(q.night_light.toggle.is_none(), s.night_light.is_none());
}
