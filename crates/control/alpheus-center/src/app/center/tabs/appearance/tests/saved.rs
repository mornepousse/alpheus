//! Tests of the Appearance tab's dealings with the daemon's settings (`saved.rs`): where a choice
//! goes (theme.toml, or the settings when it is read-only), the opacity, the tags, Reset and
//! Show as TOML. The daemon is `FakeSettings`; the files are in each test's own directory.

use crate::app::center::App;
use crate::app::center::tabs::appearance::focus::Focus;
use crate::app::center::tabs::appearance::tests::appearance::{open, to_row};
use crate::app::center::tabs::settings::testing::{body, pump, set};
use crate::backends::set::Backends;
use crate::backends::settings::testing::FakeSettings;
use crate::state::intent::action::Action;
use crate::state::overlay::Overlay;
use crate::ui::testing::draw;
use alpheus_common::temp_path::TempPath;
use alpheus_ipc::backends::daemon::NOT_RUNNING;
use alpheus_ipc::wire::settings::SettingsBody;
use alpheus_ipc::wire::settings::origin::Origin;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

/// A daemon that answers over `body`, and an app on the tab that has read it.
fn daemon(name: &str, files: &[(&str, &str)], body: SettingsBody) -> (App, TempPath, Arc<FakeSettings>, Backends) {
    let (mut a, dir) = open(name, files);
    let fake = Arc::new(FakeSettings::new(body.clone()));
    let mut b = Backends::system_isolated(
        Arc::new(crate::exec::fake::FakeExecutor::new()),
        std::env::temp_dir().join("alpheus-appearance-no-runtime"),
    );
    b.settings = fake.clone();
    a.settings.load(Ok(body));
    a.take_requests();
    (a, dir, fake, b)
}

fn screen(a: &App) -> String {
    draw(a, 100, 24).0.join("\n")
}

fn theme_toml(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("theme.toml")).unwrap_or_default()
}

fn mode(path: &std::path::Path, bits: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
}

/// The body with a saved mode, the file saying dark under it.
fn saved_mode() -> SettingsBody {
    let mut b = body();
    set(&mut b, "theme.mode", Origin::Saved, "\"light\"", Some("\"dark\""));
    b
}

#[test]
fn opacity_row_shows_under_ghost_only() {
    let (mut a, _dir) = open("opacity-shown", &[("theme.toml", "style = \"flat\"\n")]);
    assert!(!a.appearance_shows_opacity() && !screen(&a).contains("Opacity"));
    to_row(&mut a, 3);
    a.on_key_action(Action::Down);
    assert_eq!(a.appearance.focus, Focus::Style, "no row below the style: the opacity is not there");
    for style in ["ghost", "scrim", "veil"] {
        let (mut a, _dir) = open(&format!("opacity-{style}"), &[("theme.toml", &format!("style = \"{style}\"\nopacity = 0.6\n"))]);
        assert!(a.appearance_shows_opacity(), "{style}");
        assert!(screen(&a).contains("Opacity") && screen(&a).contains("0.60"), "{style}: {}", screen(&a));
        to_row(&mut a, 3);
        a.on_key_action(Action::Down);
        assert_eq!(a.appearance.focus, Focus::Opacity, "{style}");
        a.on_key_action(Action::Up);
        assert_eq!(a.appearance.focus, Focus::Style, "{style}");
    }
}

#[test]
fn opacity_steps_by_0_05_through_the_settings_verbs() {
    let (mut a, dir, fake, b) = daemon("opacity-steps", &[("theme.toml", "style = \"ghost\"\nopacity = 0.8\n")], body());
    let file = theme_toml(&dir);
    to_row(&mut a, 3);
    a.on_key_action(Action::Down);
    // Held on the key: the next value comes from the row, not from a reply.
    for _ in 0..3 {
        a.on_key_action(Action::Right);
    }
    a.on_key_action(Action::Left);
    pump(&mut a, &b);
    let asks: Vec<_> = fake.asks().into_iter().filter(|l| l.starts_with("set ")).collect();
    assert_eq!(asks, ["set theme.opacity 0.85", "set theme.opacity 0.90", "set theme.opacity 0.95", "set theme.opacity 0.90"]);
    assert_eq!(theme_toml(&dir), file, "theme.toml, writable as it is, is never the opacity's place");
}

#[test]
fn saved_theme_rows_are_tagged_saved_and_r_resets_them() {
    let mut b = saved_mode();
    set(&mut b, "theme.style", Origin::File, "\"islands\"", None);
    let (mut a, _dir, fake, back) = daemon("tags", &[("theme.toml", "mode = \"dark\"\nstyle = \"islands\"\n")], b);
    let text = screen(&a);
    assert!(text.contains("saved") && text.contains("theme.toml"), "{text}");
    to_row(&mut a, 2);
    a.on_key_action(Action::UnitRestart);
    assert!(a.take_requests().is_empty(), "a row with no saved value sends nothing");
    a.on_key_action(Action::Up);
    assert_eq!(a.appearance.focus, Focus::Mode);
    assert!(screen(&a).contains("Reset: dark from theme.toml"), "{}", screen(&a));
    a.on_key_action(Action::UnitRestart);
    pump(&mut a, &back);
    assert!(fake.asks().contains(&"reset theme.mode".to_string()), "{:?}", fake.asks());
}

#[test]
fn show_as_toml_appears_only_with_a_saved_theme_key_in_theme_tomls_words() {
    let (a, _dir, _fake, _b) = daemon("toml-none", &[], body());
    assert!(!screen(&a).contains("Show as TOML"));
    let (mut a, _dir, fake, b) = daemon("toml-saved", &[], saved_mode());
    assert!(screen(&a).contains("Show as TOML"), "{}", screen(&a));
    *fake.toml.lock().unwrap() = "mode = \"light\"\n".into();
    to_row(&mut a, 3);
    a.on_key_action(Action::Down);
    assert_eq!(a.appearance.focus, Focus::Toml);
    a.on_key_action(Action::Activate);
    pump(&mut a, &b);
    assert!(fake.asks().contains(&"toml appearance".to_string()), "{:?}", fake.asks());
    let Overlay::SettingToml(v) = &a.overlay else { panic!("the TOML overlay") };
    assert_eq!(v.text.as_deref(), Some("mode = \"light\"\n"), "no [theme] header: it pastes into theme.toml");
}

#[test]
fn a_read_only_theme_toml_sends_one_set_per_dirty_key_and_stays_untouched() {
    let (mut a, dir, fake, b) = daemon("ro-sets", &[("theme.toml", "mode = \"dark\"\n")], body());
    mode(&dir.join("theme.toml"), 0o444);
    to_row(&mut a, 3);
    a.on_key_action(Action::Right); // a style chosen, not applied
    a.on_key_action(Action::Up);
    a.on_key_action(Action::Up);
    a.on_key_action(Action::Up); // the list: the theme under the cursor is dirty too
    a.on_key_action(Action::Activate);
    pump(&mut a, &b);
    let sets: Vec<_> = fake.asks().into_iter().filter(|l| l.starts_with("set ")).collect();
    assert_eq!(sets, ["set theme.theme \"catppuccin\"", "set theme.style \"underline\""]);
    assert_eq!(theme_toml(&dir), "mode = \"dark\"\n", "untouched");
    assert_eq!(
        a.status.last.as_deref().map(|s| s.starts_with("Saved in alpheus's settings: theme.toml is read-only")),
        Some(true),
        "{:?}",
        a.status.last
    );
}

#[test]
fn a_write_refused_by_the_filesystem_falls_back_to_the_settings() {
    let (mut a, dir, fake, b) = daemon("refused", &[("theme.toml", "mode = \"dark\"\n")], body());
    // The file may be written, its folder may not take the temporary file beside it.
    mode(&dir, 0o555);
    a.on_key_action(Action::Activate);
    pump(&mut a, &b);
    mode(&dir, 0o755);
    assert!(fake.asks().iter().any(|l| l.starts_with("set theme.theme ")), "{:?}", fake.asks());
    assert_eq!(theme_toml(&dir), "mode = \"dark\"\n");
}

#[test]
fn another_write_error_stays_an_error() {
    let (mut a, dir, fake, b) = daemon("other-error", &[], body());
    // A folder where the file should be: it can be "written to", then it cannot be read.
    std::fs::create_dir(dir.join("theme.toml")).unwrap();
    a.on_key_action(Action::Activate);
    pump(&mut a, &b);
    assert!(a.status.error.as_deref().is_some_and(|e| e.starts_with("Appearance: ")), "{:?}", a.status.error);
    assert!(fake.asks().iter().all(|l| !l.starts_with("set ")), "no fall back on any error: {:?}", fake.asks());
}

#[test]
fn a_writable_theme_toml_wins_over_a_saved_key() {
    let (mut a, dir, fake, b) = daemon("wins", &[("theme.toml", "theme = \"nord\"\n")], saved_mode());
    to_row(&mut a, 1);
    a.on_key_action(Action::Right); // Dark, from the auto the file implies
    a.on_key_action(Action::Activate);
    pump(&mut a, &b);
    assert_eq!(theme_toml(&dir), "theme = \"nord\"\nmode = \"dark\"\n", "written");
    let asks = fake.asks();
    assert!(asks.contains(&"reset theme.mode".to_string()), "the saved mode no longer masks it: {asks:?}");
    assert!(asks.iter().all(|l| !l.starts_with("reset theme.theme") && !l.starts_with("reset theme.style")), "{asks:?}");
}

#[test]
fn read_only_without_the_daemon_says_so_and_changes_nothing() {
    let (mut a, dir) = open("no-daemon", &[("theme.toml", "mode = \"dark\"\n")]);
    mode(&dir.join("theme.toml"), 0o444);
    a.settings.load(Err(NOT_RUNNING.to_string()));
    a.take_requests();
    let before = (a.appearance.applied, a.theme);
    a.on_key_action(Action::Activate);
    assert!(a.take_requests().is_empty(), "nothing is sent");
    assert!(a.status.error.as_deref().is_some_and(|e| e.contains("read-only") && e.contains(NOT_RUNNING)), "{:?}", a.status.error);
    assert_eq!(theme_toml(&dir), "mode = \"dark\"\n");
    assert_eq!((a.appearance.applied, a.theme), before);
}
