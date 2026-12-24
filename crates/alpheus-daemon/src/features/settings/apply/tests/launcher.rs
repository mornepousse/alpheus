use crate::features::settings::SettingsApp;
use crate::features::settings::app::answer;
use crate::features::settings::apply::launcher::{Reach, reach};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::settings::keys::key;
use alpheus_common::temp_path::TempPath;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::launcher::launcher_config::read_config;
use alpheus_config::launcher::skin_tone::SkinTone;
use alpheus_launcher::state::queries::path_for as query_history_path;

/// A started settings state with no `launcher.toml` (its own config folder) and a state directory
/// the saved file goes to.
fn start(name: &str) -> (SettingsApp, BarConfig, TempPath) {
    let dir = TempPath::new(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let (mut app, config) = SettingsApp::at_start_with(BarConfig::default(), &dir, &mut |_| {});
    app.config_dir = dir.join("config");
    (app, config, dir)
}

fn set(s: &mut SettingsApp, c: &mut BarConfig, key: &str, value: &str) {
    let verb = SettingsVerb::Set { key: key.into(), value: value.into() };
    assert_eq!(answer(s, c, &verb).0, Reply::Done, "{key}");
}

/// What the next open reads: the held values over `launcher.toml`.
fn open(s: &SettingsApp) -> alpheus_config::launcher::launcher_config::LauncherConfig {
    read_config(&s.config_dir, &s.saved.launcher, &mut |_| {})
}

#[test]
fn rows_search_history_apply_at_the_next_open() {
    let (mut s, mut c, _dir) = start("launcher-keys-open");
    set(&mut s, &mut c, "launcher.rows", "12");
    set(&mut s, &mut c, "launcher.search", r#""https://search.example/?q={query}""#);
    set(&mut s, &mut c, "launcher.history", "300");
    let config = open(&s);
    assert_eq!((config.rows, config.history), (12, 300));
    assert_eq!(config.search, "https://search.example/?q={query}");
    for path in ["launcher.rows", "launcher.search", "launcher.history", "launcher.query_history", "launcher.recent_files"] {
        assert_eq!(reach(key(path).unwrap()), Reach::Open, "{path}: read by the next open, nothing running to carry it to");
    }
}

#[test]
fn query_history_zero_deletes_nothing() {
    let (mut s, mut c, dir) = start("launcher-keys-queries");
    set(&mut s, &mut c, "launcher.query_history", "20");
    let history = query_history_path(open(&s).files.query_history, &dir).expect("the history is on");
    std::fs::write(&history, "one\ntwo\n").unwrap();
    set(&mut s, &mut c, "launcher.query_history", "0");
    assert_eq!(query_history_path(open(&s).files.query_history, &dir), None, "off at the next open");
    assert_eq!(std::fs::read_to_string(&history).unwrap(), "one\ntwo\n", "the searches kept stay on disk");
    assert_eq!(reach(key("launcher.query_history").unwrap()), Reach::Open, "nothing deletes on apply");
}

#[test]
fn skin_tone_applies_at_the_next_symbol() {
    let (mut s, mut c, _dir) = start("launcher-keys-tone");
    set(&mut s, &mut c, "launcher.skin_tone", r#""medium-dark""#);
    assert_eq!(open(&s).skin_tone, SkinTone::MediumDark);
    assert!(matches!(
        answer(&mut s, &mut c, &SettingsVerb::Set { key: "launcher.skin_tone".into(), value: r#""purple""#.into() }).0,
        Reply::Error(_)
    ));
    assert_eq!(reach(key("launcher.skin_tone").unwrap()), Reach::Open, "the symbol picker reads it at its open");
}

#[test]
fn only_the_wallpaper_folder_reaches_something_running() {
    for path in ["launcher.wallpaper.remember", "launcher.rows"] {
        assert_eq!(reach(key(path).unwrap()), Reach::Open, "{path}");
    }
    assert_eq!(reach(key("launcher.wallpaper.dir").unwrap()), Reach::Folder);
}
