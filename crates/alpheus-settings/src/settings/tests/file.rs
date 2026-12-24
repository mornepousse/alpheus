//! Tests of the settings file: the round trip of a print and a parse, the whole write, a place for every key, the write cap.

use crate::settings::{
    file::{ReadFile, parse, print, read, write},
    saved::Saved,
    tests::support::{k, saved, state_with},
};
use alpheus_common::{settings::keys, temp_path::TempPath};

#[test]
fn parse_print_round_trip() {
    let s = saved(&[
        ("modules", r#"["launcher", "clock"]"#),
        ("height", "26"),
        ("font.size", "13.5"),
        ("clock.week_numbers", "true"),
        ("clock.format", r#""%H:%M:%S""#),
        ("notifications.rules", r#"[{ app = "Fictional Chat", action = "mute" }, { app = "Example Mail", urgency = "low" }]"#),
        ("auto.night_light", r#"{ from = "22:00", to = "06:30", temperature = 3800 }"#),
        ("auto.shield.trusted_wifi", r#"["home-5g", "cafe-guest"]"#),
        ("launcher.rows", "12"),
        ("launcher.wallpaper.dir", r#""/pictures/walls""#),
        ("theme.opacity", "0.6"),
    ]);
    let text = print(&s);
    assert_eq!(
        text,
        "modules = [\"launcher\", \"clock\"]\nheight = 26\n\n[font]\nsize = 13.5\n\n[clock]\nformat = \"%H:%M:%S\"\nweek_numbers = true\n\n\
         [launcher]\nrows = 12\n\n[launcher.wallpaper]\ndir = \"/pictures/walls\"\n\n\
         [notifications]\nrules = [{ action = \"mute\", app = \"Fictional Chat\" }, { app = \"Example Mail\", urgency = \"low\" }]\n\n\
         [auto]\nnight_light = { from = \"22:00\", temperature = 3800, to = \"06:30\" }\n\n\
         [auto.shield]\ntrusted_wifi = [\"home-5g\", \"cafe-guest\"]\n\n[theme]\nopacity = 0.6\n"
    );
    assert_eq!(parse(&text), Some((s, Vec::new())));
    assert_eq!(print(&Saved::default()), "");
}

#[test]
fn the_file_is_written_whole_and_removed_when_empty() {
    let dir = TempPath::new("settings-write");
    let s = saved(&[("height", "26"), ("clock.week_numbers", "true")]);
    write(&dir, &s).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("settings.toml")).unwrap(), "height = 26\n\n[clock]\nweek_numbers = true\n");
    assert_eq!(read(&dir), ReadFile::Read(s, Vec::new()));
    write(&dir, &Saved::default()).unwrap();
    assert!(!dir.join("settings.toml").exists(), "the last reset removes the file");
    write(&dir, &Saved::default()).unwrap();
}

#[test]
fn every_key_of_the_table_has_a_place_in_the_file() {
    let mut s = Saved::default();
    for key in keys::KEYS {
        s.set(key, toml::Value::Integer(1));
    }
    assert_eq!(s.len(), keys::KEYS.len());
    let (back, unknown) = parse(&print(&s)).unwrap();
    assert_eq!((back, unknown), (s, Vec::new()));
}

#[test]
fn a_write_over_the_read_cap_is_refused_and_the_file_kept() {
    let dir = state_with("settings-write-big", "height = 30\n");
    let mut s = saved(&[("height", "31")]);
    s.set(k("launcher.wallpaper.dir"), toml::Value::String("x".repeat(17 * 1024)));
    assert!(write(&dir, &s).is_err());
    assert_eq!(std::fs::read_to_string(dir.join("settings.toml")).unwrap(), "height = 30\n", "the file is unchanged");
}
