use super::*;
use alpheus_common::settings::keys::{self, key};
use alpheus_common::temp_path::TempPath;
use alpheus_settings::settings::file::{parse, print, write};

fn k(path: &str) -> &'static Key {
    key(path).unwrap_or_else(|| panic!("{path} is in the table"))
}

fn saved(pairs: &[(&str, &str)]) -> Saved {
    let mut s = Saved::default();
    for (path, text) in pairs {
        s.set(k(path), format!("v = {text}").parse::<toml::Table>().unwrap().remove("v").unwrap());
    }
    s
}

/// A state directory holding a settings file with `text`.
fn state_with(name: &str, text: &str) -> TempPath {
    let dir = TempPath::new(name);
    alpheus_base::state_file::write_private(&dir, "settings.toml", text.as_bytes()).unwrap();
    dir
}

fn start(config: BarConfig, dir: &Path) -> (SettingsApp, BarConfig, Vec<String>) {
    let mut lines = Vec::new();
    let (app, effective) = SettingsApp::at_start_with(config, dir, &mut |l| lines.push(l.to_string()));
    (app, effective, lines)
}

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
fn an_unknown_key_is_ignored_and_counted_never_named() {
    let text = "height = 24\nbogus = \"secret-value\"\n[hooks]\nstarted = [\"run-secret\"]\n[font]\nsize = 12.0\nfamily2 = 1\n[launcher]\nrows = 9\nactions = 3\n";
    let (s, unknown) = parse(text).unwrap();
    assert_eq!(unknown, ["bogus", "font.family2", "hooks", "launcher.actions"]);
    assert_eq!(s, saved(&[("height", "24"), ("font.size", "12.0"), ("launcher.rows", "9")]));
    let dir = state_with("settings-unknown", text);
    let (_, _, lines) = start(BarConfig::default(), &dir);
    assert!(lines.contains(&"settings: 4 unknown keys ignored".to_string()), "{lines:?}");
    assert!(lines.iter().all(|l| !l.contains("secret") && !l.contains("bogus") && !l.contains("hooks")), "{lines:?}");
}

#[test]
fn a_file_over_16_kib_is_refused_and_kept() {
    let dir = state_with("settings-big", &format!("height = 30\n# {}\n", "x".repeat(17 * 1024)));
    assert_eq!(read(&dir), ReadFile::TooLarge);
    let (app, config, lines) = start(BarConfig::default(), &dir);
    assert_eq!((config, app.saved.is_empty(), app.base.is_none()), (BarConfig::default(), true, true));
    assert_eq!(lines, ["settings: file too large"]);
    assert!(dir.join("settings.toml").is_file(), "the file is kept");
}

#[test]
fn a_link_is_not_ours() {
    let dir = state_with("settings-link", "");
    let target = dir.join("elsewhere.toml");
    std::fs::write(&target, "height = 30\n").unwrap();
    std::fs::remove_file(dir.join("settings.toml")).unwrap();
    std::os::unix::fs::symlink(&target, dir.join("settings.toml")).unwrap();
    assert_eq!(read(&dir), ReadFile::NotOurs);
    let (app, config, lines) = start(BarConfig::default(), &dir);
    assert_eq!((config.height, app.saved.is_empty()), (22, true), "the link's file is not read");
    assert_eq!(lines, ["settings: file not ours"]);
    assert!(std::fs::symlink_metadata(dir.join("settings.toml")).unwrap().file_type().is_symlink(), "the link is kept");
}

#[test]
fn a_file_that_is_not_toml_is_ignored_and_kept() {
    let dir = state_with("settings-garbled", "height = = 3\n");
    let (app, _, lines) = start(BarConfig::default(), &dir);
    assert!(app.saved.is_empty());
    assert_eq!(lines, ["settings: file not read"]);
    assert!(dir.join("settings.toml").is_file());
}

#[test]
fn saved_over_file_over_default_per_key() {
    let file =
        "height = 30\nmodules = [\"clock\", \"battery\"]\n[clock]\nformat = \"%H\"\ndate = \"\"\n[resources]\nshow = [\"cpu\", \"gpu\"]\n";
    let config = BarConfig::from_text(file).unwrap();
    let dir = state_with("settings-layers", "height = 26\n[clock]\nweek_numbers = true\ndate = \"%a\"\n[resources]\nshow = [\"memory\"]\n");
    let (app, c, _) = start(config.clone(), &dir);
    assert_eq!(c.height, 26, "a scalar replaces the file's");
    assert_eq!(c.resources.show.len(), 1, "a list replaces the whole list");
    assert_eq!(c.resources.show[0].name(), "memory");
    assert_eq!((c.clock.format.as_str(), c.clock.date.as_str(), c.clock.week_numbers), ("%H", "%a", true), "a table merges key by key");
    assert_eq!(c.modules, config.modules, "an unsaved key keeps the file's value");
    assert_eq!(c.font, config.font, "and the default stays the default");
    assert_eq!(app.base.as_deref(), Some(&config), "the file's configuration is held once something is saved");
    let origin = |p: &str| app.origin(k(p), &c);
    assert_eq!(origin("height"), Origin::Saved);
    assert_eq!(origin("clock.format"), Origin::File, "the file's value differs from the default");
    assert_eq!(origin("font.size"), Origin::Default);
    assert_eq!(origin("clock.calendar"), Origin::Default);
}

#[test]
fn one_bad_saved_value_is_dropped_alone_and_kept_in_the_file() {
    let text = "height = 70\n[font]\nsize = 15.0\n[clock]\nweek_numbers = true\n[notifications]\ntimeout = 9\n";
    let dir = state_with("settings-stale", text);
    let (app, c, lines) = start(BarConfig::default(), &dir);
    assert_eq!(c.height, 22, "the refused value is not applied");
    assert_eq!((c.font.size, c.clock.week_numbers, c.notifications.timeout), (15.0, true, 9), "the others are");
    assert_eq!(app.stale.len(), 1);
    assert_eq!(app.stale[0].key, "height");
    assert!(app.stale[0].words.contains("out of range"), "{}", app.stale[0].words);
    assert_eq!(app.origin(k("height"), &c), Origin::Stale);
    assert_eq!(app.saved.get(k("height")), Some(&toml::Value::Integer(70)), "still saved");
    assert_eq!(
        lines,
        ["settings: a saved setting was not applied: height", "settings: 3 saved settings in use"],
        "the key and a count, never a value"
    );
    assert_eq!(std::fs::read_to_string(dir.join("settings.toml")).unwrap(), text, "the file is not rewritten");
}

#[test]
fn no_file_holds_nothing() {
    let dir = TempPath::new("settings-none");
    let (app, c, lines) = start(BarConfig::default(), &dir);
    assert!(app.base.is_none() && app.saved.is_empty() && app.stale.is_empty() && !app.restart);
    assert_eq!(c, BarConfig::default());
    assert!(lines.is_empty(), "nothing to say: {lines:?}");
    assert!(!dir.exists(), "reading creates nothing");
}

/// A home-manager switch changes `height` in `bar.toml`; the saved one still wins, and a Reset goes
/// to the new file value, read at this start.
#[test]
fn reset_goes_back_to_the_file_value_read_at_this_start() {
    let dir = state_with("settings-reset", "height = 26\n");
    let first = BarConfig::from_text("height = 30\n").unwrap();
    let (app, c, _) = start(first, &dir);
    assert_eq!((c.height, app.file_value(k("height"), &c)), (26, Some(toml::Value::Integer(30))));
    let rebuilt = BarConfig::from_text("height = 40\n").unwrap();
    let (app, c, _) = start(rebuilt, &dir);
    assert_eq!(c.height, 26, "the saved value still masks the file's");
    assert_eq!(app.file_value(k("height"), &c), Some(toml::Value::Integer(40)), "Reset lands on the new file value");
    assert_eq!(app.origin(k("height"), &c), Origin::Saved);
    // Nothing saved: the configuration in effect is the file's.
    let (app, c, _) = start(BarConfig::from_text("height = 40\n").unwrap(), &TempPath::new("settings-reset-none"));
    assert_eq!(app.file_value(k("height"), &c), Some(toml::Value::Integer(40)));
    assert_eq!(app.origin(k("height"), &c), Origin::File);
    assert_eq!(app.file_value(k("launcher.rows"), &c), None, "not a bar key");
}

#[test]
fn the_start_logs_the_count_only() {
    let dir = state_with("settings-count", "height = 26\n[font]\nsize = 15.0\nfamily = \"Example Sans\"\n[clock]\nformat = \"%H:%M:%S\"\n");
    let (_, _, lines) = start(BarConfig::default(), &dir);
    assert_eq!(lines, ["settings: 4 saved settings in use"]);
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
fn removing_a_key_prunes_its_tables() {
    let mut s = saved(&[("launcher.wallpaper.dir", r#""/walls""#), ("launcher.rows", "9"), ("auto.shield.trusted_wifi", r#"["home-5g"]"#)]);
    assert!(s.remove(k("launcher.wallpaper.dir")));
    assert!(!s.remove(k("launcher.wallpaper.dir")));
    assert_eq!(s.launcher.len(), 1, "the wallpaper table went with its last key");
    assert!(s.remove(k("auto.shield.trusted_wifi")) && s.bar.is_empty());
    assert_eq!(s.len(), 1);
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
