//! What a whole `bar.toml` gives for `osd_config.rs`.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::bar::needs::Needs;
use crate::notify::osd_config::OsdConfig;
use crate::notify::osd_kind::OsdKind;
use std::path::PathBuf;

#[test]
fn osd_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(
        d.osd,
        OsdConfig {
            timeout_ms: 1300,
            width: 32,
            margin: 48,
            backlight: String::new(),
            backlight_dir: PathBuf::from("/sys/class/backlight"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    );
    assert!(d.modules.contains(&ModuleId::Osd), "on by default");
    assert_eq!(d.modules[d.modules.len() - 2..], [ModuleId::Clock, ModuleId::Power], "the clock, then the power button, last");
    assert_eq!(ModuleId::Osd.name(), "osd");
    let c = BarConfig::from_text(
        "[osd]\ntimeout_ms = 2000\nwidth = 40\nmargin = 0\nbacklight = \"intel_backlight\"\nbacklight_dir = \"/tmp/fake\"\n",
    )
    .unwrap();
    assert_eq!(
        c.osd,
        OsdConfig {
            timeout_ms: 2000,
            width: 40,
            margin: 0,
            backlight: "intel_backlight".into(),
            backlight_dir: PathBuf::from("/tmp/fake"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    );
    for t in ["[osd]\ntimeout_ms = 600", "[osd]\ntimeout_ms = 5000", "[osd]\nwidth = 24", "[osd]\nwidth = 60", "[osd]\nmargin = 400"] {
        assert!(BarConfig::from_text(t).is_ok(), "{t}: bounds included");
    }
}

#[test]
fn osd_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    for (t, want) in [
        ("[osd]\ntimeout_ms = 599", "osd.timeout_ms 599 out of range 600 to 5000 ms"),
        ("[osd]\ntimeout_ms = 5001", "osd.timeout_ms 5001"),
        ("[osd]\nwidth = 23", "osd.width 23 out of range 24 to 60 cells"),
        ("[osd]\nwidth = 61", "osd.width 61"),
        ("[osd]\nmargin = 401", "osd.margin 401 out of range 0 to 400 px"),
        ("[osd]\nbacklight = \"../intel_backlight\"", "osd.backlight"),
        ("[osd]\nbacklight = \"..\"", "osd.backlight"),
        ("[osd]\nbacklight = \"a\\u0007b\"", "osd.backlight"),
        ("[osd]\nbacklight_dir = \"sys/class/backlight\"", "osd.backlight_dir must be an absolute path"),
    ] {
        let e = err(t);
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(err("[osd]\nfade = true").contains("fade"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("osd", "[osd]\nwidth = 5\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("osd.width")));
}

#[test]
fn osd_kinds_are_read_and_checked() {
    use OsdKind::*;
    let all = "\"volume\", \"mic\", \"brightness\", \"bluetooth\", \"dnd\", \"profile\", \"layout\", \"track\"";
    let three = [Volume, Mic, Brightness];
    // text, then the kinds read, or the words the error holds.
    let rows: Vec<(String, Result<&[OsdKind], &str>)> = vec![
        ("[osd]\nwidth = 40\n".into(), Ok(&three)), // absent: the three levels
        (format!("[osd]\nkinds = [{all}]\n"), Ok(&[Volume, Mic, Brightness, Bluetooth, Dnd, Profile, Layout, Track])),
        ("[osd]\nkinds = []\n".into(), Ok(&[])), // no pill at all
        ("[osd]\nkinds = [\"bluetooth\"]\n".into(), Ok(&[Bluetooth])),
        ("[osd]\nkinds = [\"wifi\"]\n".into(), Err("wifi")),
        ("[osd]\nkinds = [\"Volume\"]\n".into(), Err("Volume")), // lower case only
        ("[osd]\nkinds = [\"mic\", \"mic\"]\n".into(), Err("osd.kinds: duplicate \"mic\"")),
        ("modules = [\"osd\", \"clock\"]\n[osd]\nkinds = [\"dnd\"]\n".into(), Err("osd.kinds: \"dnd\" needs \"notifications\" in modules")),
        ("modules = [\"osd\", \"notifications\"]\n[osd]\nkinds = [\"dnd\"]\n".into(), Ok(&[Dnd])),
        ("[osd]\nkinds = [\"dnd\"]\n".into(), Ok(&[Dnd])), // the default modules hold notifications
        // no other kind needs a module
        ("modules = [\"osd\", \"clock\"]\n[osd]\nkinds = [\"bluetooth\", \"profile\"]\n".into(), Ok(&[Bluetooth, Profile])),
    ];
    assert_eq!(OsdConfig::default().kinds, three);
    for (text, want) in rows {
        match (BarConfig::from_text(&text), want) {
            (Ok(c), Ok(kinds)) => assert_eq!(c.osd.kinds, kinds, "{text:?}"),
            (Err(e), Err(words)) => assert!(e.contains(words), "{text:?}: {e}"),
            (got, want) => panic!("{text:?}: {got:?} against {want:?}"),
        }
    }
    let (c, w) = BarConfig::load(&file("osd-kinds", "[osd]\nkinds = [\"wifi\"]\n"));
    assert_eq!(c, BarConfig::default());
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid")));
}

#[test]
fn each_osd_kind_needs_its_source() {
    assert_eq!(OsdKind::Volume.needs(), Needs::SOUND.or(Needs::OSD_SCOPE));
    assert_eq!(OsdKind::Mic.needs(), Needs::SOUND.or(Needs::OSD_SCOPE));
    assert_eq!(OsdKind::Brightness.needs(), Needs::NONE);
    assert_eq!(OsdKind::Bluetooth.needs(), Needs::BLUETOOTH);
    assert_eq!(OsdKind::Dnd.needs(), Needs::NONE);
    assert_eq!(OsdKind::Profile.needs(), Needs::POWER_PROFILE);
    assert_eq!(OsdKind::Layout.needs(), Needs::KEYBOARD);
    assert_eq!(OsdKind::Track.needs(), Needs::MEDIA);
}
