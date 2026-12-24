use crate::features::settings::SettingsApp;
use crate::features::settings::app::{answer, body_of};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::key;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::temp_path::TempPath;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::{self};
use alpheus_config::bar::bar_config::FontConfig;
use alpheus_config::bar::{bar_config::BarConfig, keys::get_key};
use std::path::Path;

fn k(path: &str) -> &'static Key {
    key(path).unwrap_or_else(|| panic!("{path} is in the table"))
}

/// A started settings state over `text` as `bar.toml`, no file in its state directory.
fn start(name: &str, text: &str) -> (SettingsApp, BarConfig, TempPath) {
    let dir = TempPath::new(name);
    let config = BarConfig::from_text(text).unwrap();
    let (mut app, effective) = SettingsApp::at_start_with(config, &dir, &mut |_| {});
    // Never the user's launcher.toml: this test's own folder, empty unless the test writes one.
    app.config_dir = dir.join("config");
    (app, effective, dir)
}

fn set(key: &str, value: &str) -> SettingsVerb {
    SettingsVerb::Set { key: key.into(), value: value.into() }
}

fn check(key: &str, value: &str) -> SettingsVerb {
    SettingsVerb::Check { key: key.into(), value: value.into() }
}

fn file(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join("settings.toml")).ok()
}

#[test]
fn check_changes_nothing() {
    let (mut s, mut c, dir) = start("verbs-check", "modules = [\"clock\"]");
    let before = c.clone();
    assert_eq!(answer(&mut s, &mut c, &check("height", "30")).0, Reply::Done);
    assert_eq!(
        answer(&mut s, &mut c, &check("modules", r#"["clock", "bluetooth"]"#)).0,
        Reply::Restart("to start the Bluetooth reader".into())
    );
    assert!(matches!(answer(&mut s, &mut c, &check("height", "99")).0, Reply::Error(_)));
    assert_eq!((file(&dir), c, s.saved.is_empty(), s.base.is_none(), s.restart), (None, before, true, true, false));
}

#[test]
fn set_validates_writes_and_reports() {
    let (mut s, mut c, dir) = start("verbs-set", "");
    let words = BarConfig::from_text("height = 99").unwrap_err();
    assert_eq!(answer(&mut s, &mut c, &set("height", "99")).0, Reply::Error(words), "the file's own words");
    assert_eq!((file(&dir), c.height), (None, 22), "a refused change writes nothing");
    let (reply, changed) = answer(&mut s, &mut c, &set("height", "30"));
    assert_eq!((reply, changed.iter().map(|k| k.path).collect::<Vec<_>>()), (Reply::Done, vec!["height"]));
    assert_eq!((file(&dir).as_deref(), c.height), (Some("height = 30\n"), 30));
    assert!(s.base.is_some(), "the file's configuration is held once something is saved");
    assert!(matches!(answer(&mut s, &mut c, &set("height", "tall")).0, Reply::Error(_)), "a type error is an error");
    assert!(matches!(answer(&mut s, &mut c, &set("bogus", "1")).0, Reply::Error(_)), "a key outside the table");
    assert!(matches!(answer(&mut s, &mut c, &set("height", "1\n2")).0, Reply::Error(_)), "one value only");
    assert_eq!(file(&dir).as_deref(), Some("height = 30\n"));
}

#[test]
fn set_the_same_value_writes_nothing() {
    let (mut s, mut c, dir) = start("verbs-same", "");
    answer(&mut s, &mut c, &set("height", "30"));
    let before = std::fs::metadata(dir.join("settings.toml")).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let (reply, changed) = answer(&mut s, &mut c, &set("height", "30"));
    assert_eq!((reply, changed.len()), (Reply::Done, 0));
    assert_eq!(std::fs::metadata(dir.join("settings.toml")).unwrap().modified().unwrap(), before);
}

#[test]
fn a_set_that_starts_a_source_saves_then_asks_for_the_restart() {
    let (mut s, mut c, dir) = start("verbs-restart", "modules = [\"clock\"]");
    assert_eq!(answer(&mut s, &mut c, &set("modules", r#"["clock", "bluetooth"]"#)).0, Reply::Done);
    assert!(s.restart, "the loop ends after the reply");
    assert_eq!(file(&dir).as_deref(), Some("modules = [\"clock\", \"bluetooth\"]\n"), "saved before the restart");
    let (mut s, mut c, _) = start("verbs-no-restart", "modules = [\"clock\"]");
    answer(&mut s, &mut c, &set("clock.format", "\"%H\""));
    assert!(!s.restart);
}

#[test]
fn a_write_that_fails_changes_nothing() {
    let (mut s, mut c, dir) = start("verbs-nowrite", "");
    std::fs::create_dir_all(&*dir).unwrap();
    std::fs::write(dir.join("afile"), "").unwrap();
    s.dir = dir.join("afile");
    let before = c.clone();
    assert_eq!(answer(&mut s, &mut c, &set("height", "30")).0, Reply::Error("settings were not saved".into()));
    assert_eq!((c, s.saved.is_empty(), s.base.is_none()), (before, true, true));
}

#[test]
fn reset_goes_back_and_forgets_the_value() {
    let (mut s, mut c, dir) = start("verbs-reset", "height = 26");
    answer(&mut s, &mut c, &set("height", "30"));
    answer(&mut s, &mut c, &set("font.size", "14.0"));
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Reset("height".into())).0, Reply::Done);
    assert_eq!((c.height, file(&dir).as_deref()), (26, Some("[font]\nsize = 14.0\n")), "back to the file's value");
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Reset("height".into())).0, Reply::Done, "nothing saved: nothing to do");
    assert!(matches!(answer(&mut s, &mut c, &SettingsVerb::Reset("bogus".into())).0, Reply::Error(_)));
}

#[test]
fn reset_page_removes_only_that_pages_keys() {
    let (mut s, mut c, dir) = start("verbs-reset-page", "");
    s.saved.set(k("launcher.rows"), toml::Value::Integer(12));
    answer(&mut s, &mut c, &set("height", "30"));
    answer(&mut s, &mut c, &set("font.size", "14.0"));
    answer(&mut s, &mut c, &set("notifications.timeout", "9"));
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::ResetPage(Page::Bar)).0, Reply::Done);
    assert_eq!((c.height, c.font.size, c.notifications.timeout), (22, FontConfig::default().size, 9));
    let text = file(&dir).unwrap();
    assert!(text.contains("timeout = 9") && !text.contains("height") && !text.contains("size"), "{text}");
    assert!(s.saved.get(k("launcher.rows")).is_some(), "another page's keys stay");
}

#[test]
fn the_last_reset_removes_the_file() {
    let (mut s, mut c, dir) = start("verbs-last", "height = 26");
    answer(&mut s, &mut c, &set("height", "30"));
    assert!(file(&dir).is_some());
    answer(&mut s, &mut c, &SettingsVerb::Reset("height".into()));
    assert_eq!((file(&dir), s.base.is_none(), c.height), (None, true, 26), "no file, nothing held");
}

#[test]
fn a_reset_that_stops_a_source_asks_for_the_restart() {
    let (mut s, mut c, _) = start("verbs-reset-restart", "modules = [\"clock\"]");
    answer(&mut s, &mut c, &set("modules", r#"["clock", "bluetooth"]"#));
    s.restart = false;
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Reset("modules".into())).0, Reply::Done);
    assert!(s.restart);
}

#[test]
fn toml_of_a_page_parses_as_bar_toml_to_the_same_values() {
    let (mut s, mut c, _) = start("verbs-toml", "");
    answer(&mut s, &mut c, &set("height", "30"));
    answer(&mut s, &mut c, &set("clock.format", "\"%H:%M:%S\""));
    answer(&mut s, &mut c, &set("modules", r#"["clock", "volume"]"#));
    answer(&mut s, &mut c, &set("notifications.timeout", "9"));
    let Reply::Settings(text) = answer(&mut s, &mut c, &SettingsVerb::Toml(Page::Bar)).0 else { panic!("a body") };
    assert!(!text.contains("timeout"), "only the page's keys: {text}");
    let read = BarConfig::from_text(&text).unwrap();
    for path in ["height", "clock.format", "modules"] {
        assert_eq!(get_key(&read, path), get_key(&c, path), "{path}");
    }
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Toml(Page::Launcher)).0, Reply::Settings(String::new()));
}

#[test]
fn apps_are_empty_until_the_notification_history_lists_them() {
    let (mut s, mut c, _) = start("verbs-apps", "");
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Apps).0, Reply::Settings(String::new()));
}

/// A `theme.toml` in this test's own config folder (the state directory made first, owner-only).
fn theme_file(s: &SettingsApp, text: &str) {
    std::fs::create_dir_all(&s.dir).unwrap();
    std::fs::set_permissions(&s.dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    std::fs::create_dir_all(&s.config_dir).unwrap();
    std::fs::write(s.config_dir.join("theme.toml"), text).unwrap();
}

#[test]
fn an_unknown_theme_name_is_refused_with_theme_tomls_words() {
    let (mut s, mut c, dir) = start("verbs-theme-refused", "");
    let words = alpheus_common::theme::settings::parse_settings("theme = \"nosuch\"").1.remove(0);
    assert_eq!(answer(&mut s, &mut c, &set("theme.theme", "\"nosuch\"")).0, Reply::Error(words.clone()));
    assert_eq!(answer(&mut s, &mut c, &check("theme.theme", "\"nosuch\"")).0, Reply::Error(words));
    assert!(matches!(answer(&mut s, &mut c, &set("theme.mode", "\"blue\"")).0, Reply::Error(w) if w.contains("mode must be")));
    assert!(matches!(answer(&mut s, &mut c, &set("theme.opacity", "2.0")).0, Reply::Error(w) if w.contains("opacity")));
    assert!(matches!(answer(&mut s, &mut c, &set("theme.style", "7")).0, Reply::Error(_)), "a type error is an error");
    assert_eq!((file(&dir), s.saved.is_empty()), (None, true), "a refusal writes nothing");
}

#[test]
fn a_theme_key_is_saved_applied_listed_and_reset() {
    let (mut s, mut c, dir) = start("verbs-theme", "");
    theme_file(&s, "theme = \"gruvbox\"\nmode = \"dark\"\n");
    assert_eq!(answer(&mut s, &mut c, &check("theme.mode", "\"light\"")).0, Reply::Done);
    let (reply, changed) = answer(&mut s, &mut c, &set("theme.mode", "\"light\""));
    assert_eq!((reply, changed.iter().map(|k| k.path).collect::<Vec<_>>()), (Reply::Done, vec!["theme.mode"]));
    answer(&mut s, &mut c, &set("theme.opacity", "0.6"));
    assert_eq!(file(&dir).as_deref(), Some("[theme]\nopacity = 0.6\nmode = \"light\"\n"), "in the table's order");
    assert!(!s.restart, "a theme key never restarts");
    let body = body_of(&s, &c);
    let row = |p: &str| body.rows.iter().find(|r| r.key.path == p).unwrap_or_else(|| panic!("{p}"));
    let mode = row("theme.mode");
    assert_eq!((mode.origin, mode.value.as_str(), mode.file_value.as_deref()), (Origin::Saved, "\"light\"", Some("\"dark\"")));
    let theme = row("theme.theme");
    assert_eq!((theme.origin, theme.value.as_str(), theme.file_value.clone()), (Origin::File, "\"gruvbox\"", None));
    assert_eq!((row("theme.opacity").origin, row("theme.opacity").value.as_str()), (Origin::Saved, "0.6"));
    assert_eq!(row("theme.style").origin, Origin::Default);
    assert_eq!(row("theme.module_colors").value, "\"icons\"");
    settings::encode(&body).unwrap();
    // Reset goes back to the file's value.
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Reset("theme.mode".into())).0, Reply::Done);
    assert_eq!(file(&dir).as_deref(), Some("[theme]\nopacity = 0.6\n"));
    let body = body_of(&s, &c);
    let mode = body.rows.iter().find(|r| r.key.path == "theme.mode").unwrap();
    assert_eq!((mode.origin, mode.value.as_str(), mode.file_value.clone()), (Origin::File, "\"dark\"", None));
}

#[test]
fn a_saved_theme_value_that_stopped_passing_is_listed_stale() {
    let (mut s, c, _) = start("verbs-theme-stale", "");
    s.saved.set(k("theme.style"), toml::Value::String("nosuch".into()));
    let body = body_of(&s, &c);
    let row = body.rows.iter().find(|r| r.key.path == "theme.style").unwrap();
    assert_eq!((row.origin, row.value.as_str()), (Origin::Stale, "\"nosuch\""));
    assert!(row.note.as_deref().is_some_and(|n| n.contains("style")), "{:?}", row.note);
}

#[test]
fn the_toml_of_appearance_is_in_theme_tomls_words() {
    let (mut s, mut c, _) = start("verbs-theme-toml", "");
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Toml(Page::Appearance)).0, Reply::Settings(String::new()));
    answer(&mut s, &mut c, &set("theme.mode", "\"light\""));
    answer(&mut s, &mut c, &set("theme.opacity", "0.6"));
    let Reply::Settings(text) = answer(&mut s, &mut c, &SettingsVerb::Toml(Page::Appearance)).0 else { panic!("a text") };
    assert_eq!(text, "opacity = 0.6\nmode = \"light\"\n", "no [theme] header: it pastes into theme.toml");
    let (settings, warnings) = alpheus_common::theme::settings::parse_settings(&text);
    assert_eq!((settings.mode, warnings.len()), (alpheus_common::theme::settings::mode_setting::ModeSetting::Light, 0));
}

/// A `launcher.toml` in this test's own config folder.
fn launcher_file(s: &SettingsApp, text: &str) {
    // The state directory first, owner-only as the settings file wants it.
    std::fs::create_dir_all(&s.dir).unwrap();
    std::fs::set_permissions(&s.dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    std::fs::create_dir_all(&s.config_dir).unwrap();
    std::fs::write(s.config_dir.join("launcher.toml"), text).unwrap();
}

#[test]
fn a_launcher_key_is_validated_by_the_launchers_checks_and_saved() {
    let (mut s, mut c, dir) = start("verbs-launcher", "");
    launcher_file(&s, "rows = 8\nhistory = 50\n");
    let words = alpheus_config::launcher::launcher_config::LauncherConfig::from_text("rows = 99").unwrap_err();
    assert_eq!(answer(&mut s, &mut c, &set("launcher.rows", "99")).0, Reply::Error(words), "the file's own words");
    assert_eq!(answer(&mut s, &mut c, &check("launcher.rows", "12")).0, Reply::Done);
    assert_eq!((file(&dir), s.saved.is_empty()), (None, true), "a check and a refusal write nothing");
    let (reply, changed) = answer(&mut s, &mut c, &set("launcher.rows", "12"));
    assert_eq!((reply, changed.iter().map(|k| k.path).collect::<Vec<_>>()), (Reply::Done, vec!["launcher.rows"]));
    answer(&mut s, &mut c, &set("launcher.wallpaper.remember", "false"));
    assert_eq!(file(&dir).as_deref(), Some("[launcher]\nrows = 12\n\n[launcher.wallpaper]\nremember = false\n"));
    assert!(!s.restart, "no source starts");
    // Then the listing: the saved value, and what the file says under it.
    let body = body_of(&s, &c);
    let row = |p: &str| body.rows.iter().find(|r| r.key.path == p).unwrap_or_else(|| panic!("{p}"));
    let rows = row("launcher.rows");
    assert_eq!((rows.origin, rows.value.as_str(), rows.file_value.as_deref()), (Origin::Saved, "12", Some("8")));
    let history = row("launcher.history");
    assert_eq!((history.origin, history.value.as_str(), history.file_value.clone()), (Origin::File, "50", None));
    assert_eq!(row("launcher.skin_tone").origin, Origin::Default);
    assert_eq!(row("launcher.wallpaper.dir").value, "\"\"");
    settings::encode(&body).unwrap();
    // Reset goes back to the file's value.
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Reset("launcher.rows".into())).0, Reply::Done);
    assert_eq!(file(&dir).as_deref(), Some("[launcher.wallpaper]\nremember = false\n"));
}

#[test]
fn a_saved_launcher_value_that_stopped_passing_is_listed_stale() {
    let (mut s, mut c, _) = start("verbs-launcher-stale", "");
    s.saved.set(k("launcher.rows"), toml::Value::Integer(99));
    let body = body_of(&s, &c);
    let rows = body.rows.iter().find(|r| r.key.path == "launcher.rows").unwrap();
    assert_eq!((rows.origin, rows.value.as_str()), (Origin::Stale, "99"));
    assert!(rows.note.as_deref().is_some_and(|n| n.contains("rows")), "{:?}", rows.note);
    let _ = &mut c;
}

#[test]
fn the_listing_says_where_each_value_comes_from() {
    let (mut s, mut c, _) = start("verbs-list", "height = 26\n[font]\nsize = 11.0\n");
    answer(&mut s, &mut c, &set("height", "30"));
    let body = body_of(&s, &c);
    let row = |p: &str| body.rows.iter().find(|r| r.key.path == p).unwrap_or_else(|| panic!("{p}"));
    assert_eq!(
        (row("height").origin, row("height").value.as_str(), row("height").file_value.as_deref()),
        (Origin::Saved, "30", Some("26"))
    );
    assert_eq!((row("font.size").origin, row("font.size").file_value.clone()), (Origin::File, None));
    assert_eq!(row("clock.format").origin, Origin::Default);
    assert!(!body.shield);
    settings::encode(&body).unwrap();
}

#[test]
fn night_light_refused_with_quick_night_light() {
    let (mut s, mut c, dir) = start("night-quick", "[quick]\nnight_light = { toggle = [\"my-night\"] }\n");
    let words =
        BarConfig::from_text("[quick]\nnight_light = { toggle = [\"my-night\"] }\n[auto.night_light]\nfrom = \"22:00\"\nto = \"06:30\"\n")
            .unwrap_err();
    assert_eq!(
        answer(&mut s, &mut c, &set("auto.night_light", r#"{ from = "22:00", to = "06:30" }"#)).0,
        Reply::Error(words),
        "the file's own words"
    );
    assert_eq!((file(&dir), c.auto.night_light), (None, None), "nothing saved, nothing in effect");
}

#[test]
fn trusted_wifi_needs_a_configured_shield() {
    let (mut s, mut c, dir) = start("trusted-no-shield", "");
    let words = BarConfig::from_text("[auto.shield]\ntrusted_wifi = [\"home-5g\"]\n").unwrap_err();
    assert_eq!(answer(&mut s, &mut c, &set("auto.shield.trusted_wifi", r#"["home-5g"]"#)).0, Reply::Error(words));
    assert_eq!((file(&dir), c.auto.shield), (None, None));
}

const BATTERY: &str = "modules = [\"battery\"]\n";

#[test]
fn charge_limit_is_applied_as_at_a_reconnection() {
    let (mut s, mut c, dir) = start("charge-set", BATTERY);
    let why = Reply::Restart("to ask UPower for the charge limit again".into());
    assert_eq!(answer(&mut s, &mut c, &check("battery.charge_limit", "true")).0, why, "the confirmation says why");
    assert_eq!(answer(&mut s, &mut c, &set("battery.charge_limit", "true")).0, Reply::Done);
    assert_eq!((c.battery.charge_limit, s.restart), (Some(true), true), "saved, the start rule reads it");
    assert_eq!(file(&dir).as_deref(), Some("[battery]\ncharge_limit = true\n"));
}

#[test]
fn charge_limit_reset_leaves_it_alone() {
    let (mut s, mut c, _dir) = start("charge-reset", BATTERY);
    answer(&mut s, &mut c, &set("battery.charge_limit", "false"));
    s.restart = false;
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::Reset("battery.charge_limit".into())).0, Reply::Done);
    assert_eq!((c.battery.charge_limit, s.restart), (None, true), "unset: UPower's limit is never touched after the start");
}

#[test]
fn a_reset_that_would_restart_is_answerable_as_a_dry_run() {
    let (mut s, mut c, dir) = start("verbs-check-reset", "modules = [\"clock\"]");
    answer(&mut s, &mut c, &set("modules", r#"["clock", "bluetooth"]"#));
    s.restart = false; // as after the restart that applied it
    let (saved, config, written) = (s.saved.clone(), c.clone(), file(&dir));
    let reply = answer(&mut s, &mut c, &SettingsVerb::CheckReset("modules".into())).0;
    assert!(matches!(reply, Reply::Restart(_)), "{reply:?}");
    let page = Page::Bar;
    assert!(matches!(answer(&mut s, &mut c, &SettingsVerb::CheckResetPage(page)).0, Reply::Restart(_)));
    assert_eq!((s.saved, c, file(&dir), s.restart), (saved, config, written, false), "a dry run changes nothing");
}

#[test]
fn a_dry_run_of_a_reset_with_nothing_saved_is_done() {
    let (mut s, mut c, _dir) = start("verbs-check-reset-none", "");
    assert_eq!(answer(&mut s, &mut c, &SettingsVerb::CheckReset("height".into())).0, Reply::Done);
}
