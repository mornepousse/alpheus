//! What a whole `bar.toml` gives for `tray_config.rs`.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::modules::passive::Passive;
use crate::modules::tray_config::{TRAY_ICONS_MAX, TrayConfig};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[test]
fn tray_and_clock_keys_parse_with_defaults() {
    let d = BarConfig::default();
    assert_eq!(d.tray, TrayConfig { passive: Passive::Dim, icons: BTreeMap::new() });
    assert_eq!((d.clock.calendar, d.clock.week_numbers), (true, false), "the calendar on, week numbers off");
    assert_eq!(BarConfig::from_text("height = 22").unwrap().tray, TrayConfig::default(), "absent: defaults");
    let text = "[tray]\npassive = \"hide\"\n[tray.icons]\nkeepassxc = \"\u{f030b}\"\n\
                    [clock]\ncalendar = false\nweek_numbers = true\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!(c.tray.passive, Passive::Hide);
    assert_eq!(c.tray.icons.get("keepassxc").map(String::as_str), Some("\u{f030b}"));
    assert_eq!((c.clock.calendar, c.clock.week_numbers), (false, true));
    assert_eq!((c.clock.format.as_str(), c.clock.date.as_str()), ("%H:%M", "%a %e %b"), "the other clock keys keep their defaults");
    assert_eq!(BarConfig::from_text("[tray]\npassive = \"show\"").unwrap().tray.passive, Passive::Show);
    assert_eq!(BarConfig::from_text("[tray]\npassive = \"dim\"").unwrap().tray.passive, Passive::Dim);
}

#[test]
fn minimal_bar_options_parse_with_backward_compatible_defaults() {
    use crate::modules::resources::display::ResourceDisplay;
    let d = BarConfig::default();
    assert!(d.clock.center);
    assert!(!BarConfig::from_text("[clock]\ncenter = false\n").unwrap().clock.center);
    assert!(d.workspaces.dots);
    assert_eq!(d.resources.display, ResourceDisplay::Text);
    assert!(!d.volume.compact);
    assert!(!d.bluetooth.compact);

    let text = "[clock]\ncenter = true\n[workspaces]\ndots = false\n[resources]\ndisplay = \"auto\"\n\
                [volume]\ncompact = true\n[bluetooth]\ncompact = true\n";
    let c = BarConfig::from_text(text).unwrap();
    assert!(c.clock.center);
    assert!(!c.workspaces.dots);
    assert_eq!(c.resources.display, ResourceDisplay::Auto);
    assert!(c.volume.compact);
    assert!(c.bluetooth.compact);

    let bars = BarConfig::from_text("[resources]\ndisplay = \"bars\"\n").unwrap();
    assert_eq!(bars.resources.display, ResourceDisplay::Bars);
    assert!(BarConfig::from_text("[resources]\ndisplay = \"sparkline\"\n").is_err());
}

#[test]
fn tray_icons_keys_are_lowercased() {
    let c = BarConfig::from_text("[tray.icons]\nDiscord = \"\u{f066f}\"\n\"KeePassXC\" = \"\u{f030b}\"\n").unwrap();
    let keys: Vec<&str> = c.tray.icons.keys().map(String::as_str).collect();
    assert_eq!(keys, ["discord", "keepassxc"]);
}

#[test]
fn invalid_passive_mode_is_an_error() {
    let e = BarConfig::from_text("[tray]\npassive = \"blink\"").unwrap_err();
    assert!(e.contains("blink"), "{e}");
    let (c, w) = BarConfig::load(&file("passive", "[tray]\npassive = \"blink\"\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid")));
}

#[test]
fn tray_icons_are_checked() {
    let icons = |n: usize| {
        format!(
            "[tray.icons]\n{}",
            (0..n).fold(String::new(), |mut out, i| {
                let _ = writeln!(out, "app{i} = \"x\"");
                out
            })
        )
    };
    let foo = "tray.icons.\"foo\""; // the key is escaped ({key:?}, not {key}), never tray.icons.foo
    // A literal quote stands in for a TOML-escaped control character (ESC, a newline…): `{key:?}`
    // must escape it, `{key}` would print it raw and could inject the character into the log line.
    let quoted = "fo\\\"o";
    let case = "another key differs from it only by case";
    // text, then the words its error holds; None: the file is accepted.
    let rows: Vec<(String, Option<Vec<&str>>)> = vec![
        ("foo = \"abc\"".into(), Some(vec![foo])), // three cells
        ("foo = \"日a\"".into(), Some(vec![foo])), // a wide character and one more: three cells
        ("foo = \"\"".into(), Some(vec![foo])),
        ("foo = \"\u{301}\"".into(), Some(vec![foo])),  // a lone combining mark: no cell
        ("foo = \"a\\u0007\"".into(), Some(vec![foo])), // a control character
        ("\"\" = \"x\"".into(), Some(vec!["empty key"])),
        ("\" \" = \"x\"".into(), Some(vec!["empty key"])), // a blank key
        ("\" discord\" = \"x\"".into(), Some(vec!["blanks around the key"])),
        ("\"discord \" = \"x\"".into(), Some(vec!["blanks around the key"])), // trailing blanks too
        ("foo = \"x\"".into(), None),
        ("foo = \"ab\"".into(), None),
        ("foo = \"日\"".into(), None),
        ("foo = \"\u{f066f}\"".into(), None), // one or two cells
        ("\"a\\u0007b\" = \"x\"".into(), Some(vec!["tray.icons.", "control character"])),
        ("discord = \"x\"".into(), None), // an ordinary key still passes
        ("Discord = \"x\"\ndiscord = \"y\"".into(), Some(vec!["tray.icons.", case])),
        ("discord = \"x\"\nsteam = \"y\"".into(), None), // distinct keys
        ("'fo\"o' = \"abc\"".into(), Some(vec![quoted])),
        ("'Fo\"o' = \"x\"\n'fo\"o' = \"y\"".into(), Some(vec![quoted])),
    ];
    for (text, words) in rows {
        let got = BarConfig::from_text(&format!("[tray.icons]\n{text}\n"));
        match words {
            None => assert!(got.is_ok(), "{text}: {got:?}"),
            Some(words) => {
                let e = got.expect_err(&text);
                assert!(words.iter().all(|w| e.contains(w)), "{text}: {e}");
            }
        }
    }
    assert_eq!(BarConfig::from_text(&icons(TRAY_ICONS_MAX)).unwrap().tray.icons.len(), TRAY_ICONS_MAX);
    let e = BarConfig::from_text(&icons(TRAY_ICONS_MAX + 1)).unwrap_err();
    assert!(e.contains("tray.icons") && e.contains("128"), "{e}");
    let (c, w) = BarConfig::load(&file("icon-case", "[tray.icons]\nSteam = \"x\"\nSTEAM = \"y\"\n"));
    assert_eq!(c, BarConfig::default(), "defaults, never one of the two glyphs picked silently");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid")));
}

#[test]
fn unknown_tray_key_is_an_error() {
    let e = BarConfig::from_text("[tray]\ncolour = \"red\"").unwrap_err();
    assert!(e.contains("colour"), "{e}");
    assert!(BarConfig::from_text("[tray.icons]\nanything = \"x\"").is_ok(), "[tray.icons] takes any key");
}

#[test]
fn clock_zones_and_calendars_parse_and_are_checked() {
    let d = BarConfig::default();
    assert!(d.clock.zones.is_empty() && d.clock.calendars.is_empty());

    let ok = BarConfig::from_text(
        "[clock]\nzones = [\"UTC\", \"America/New_York\", \"Tokyo=Asia/Tokyo\", \"Etc/GMT+5\"]\n\
         calendars = [\"~/.local/share/calendars\", \"/var/tmp/work.ics\"]\n",
    )
    .unwrap();
    assert_eq!(ok.clock.zones, ["UTC", "America/New_York", "Tokyo=Asia/Tokyo", "Etc/GMT+5"]);
    assert_eq!(ok.clock.calendars, ["~/.local/share/calendars", "/var/tmp/work.ics"]);

    for bad in [
        "[clock]\nzones = [\"\"]\n",
        "[clock]\nzones = [\"=UTC\"]\n",
        "[clock]\nzones = [\"/etc/passwd\"]\n",
        "[clock]\nzones = [\"../UTC\"]\n",
        "[clock]\nzones = [\"America/New York\"]\n",
        "[clock]\nzones = [\"a\\u0007=UTC\"]\n",
        "[clock]\nzones = [\"UTC\", \"UTC\", \"UTC\", \"UTC\", \"UTC\", \"UTC\", \"UTC\", \"UTC\", \"UTC\"]\n",
    ] {
        let e = BarConfig::from_text(bad).expect_err(bad);
        assert!(e.contains("clock.zones"), "{bad}: {e}");
    }

    for bad in [
        "[clock]\ncalendars = [\"\"]\n",
        "[clock]\ncalendars = [\"relative/path.ics\"]\n",
        "[clock]\ncalendars = [\"/tmp/a\\u0007.ics\"]\n",
        "[clock]\ncalendars = [\"/a\", \"/b\", \"/c\", \"/d\", \"/e\", \"/f\", \"/g\", \"/h\", \"/i\"]\n",
    ] {
        let e = BarConfig::from_text(bad).expect_err(bad);
        assert!(e.contains("clock.calendars"), "{bad}: {e}");
    }
}
