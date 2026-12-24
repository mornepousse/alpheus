use crate::app::center::App;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::settings::testing::{app, body, rig, set};
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use alpheus_common::settings::keys::key;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::widget::Widget;
use alpheus_common::wire::settings::origin::Origin;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

fn key_(a: &mut App, code: KeyCode) {
    a.on_key(KeyEvent::new(code, KeyModifiers::NONE), Instant::now());
}

fn focus(a: &mut App, path: &'static str) {
    a.focus =
        a.items().iter().position(|i| *i == Item::Setting(SettingItem::Row(path))).unwrap_or_else(|| panic!("{path} is not on the page"));
}

fn launcher_app(b: alpheus_common::wire::settings::SettingsBody) -> App {
    let mut a = app(b);
    a.settings.set_page(Page::Launcher);
    a
}

#[test]
fn the_page_lists_the_launchers_eight_keys_in_order() {
    let a = launcher_app(body());
    let paths: Vec<&str> = a.settings.rows.iter().map(|r| r.key.path).collect();
    assert_eq!(
        paths,
        [
            "launcher.rows",
            "launcher.search",
            "launcher.history",
            "launcher.query_history",
            "launcher.recent_files",
            "launcher.skin_tone",
            "launcher.wallpaper.dir",
            "launcher.wallpaper.remember",
        ]
    );
}

#[test]
fn zero_reads_off_for_search_history_and_recent_files() {
    let mut b = body();
    set(&mut b, "launcher.query_history", Origin::Default, "0", None);
    set(&mut b, "launcher.recent_files", Origin::Default, "0", None);
    set(&mut b, "launcher.history", Origin::Default, "0", None);
    let a = launcher_app(b);
    let shown = |p: &str| a.settings.rows.iter().find(|r| r.key.path == p).unwrap().value.clone();
    assert_eq!(shown("launcher.query_history"), "off");
    assert_eq!(shown("launcher.recent_files"), "off");
    assert_eq!(shown("launcher.history"), "0", "the history size is a number, not an off switch");
}

#[test]
fn skin_tone_is_a_chooser_of_six_words() {
    let Widget::Chooser(words) = key("launcher.skin_tone").unwrap().widget else { panic!("a chooser") };
    assert_eq!(words, ["none", "light", "medium-light", "medium", "medium-dark", "dark"]);
    let mut b = body();
    set(&mut b, "launcher.skin_tone", Origin::Saved, "\"dark\"", None);
    let mut a = launcher_app(b);
    focus(&mut a, "launcher.skin_tone");
    key_(&mut a, KeyCode::Left);
    assert!(a.take_requests().is_empty(), "the arrows only move it");
    key_(&mut a, KeyCode::Enter);
    let sent: Vec<String> = a
        .take_requests()
        .into_iter()
        .filter_map(|r| match r {
            Request::Do(Op::Settings(SettingsOp::Set { key, value })) => Some(format!("{key} {value}")),
            _ => None,
        })
        .collect();
    assert_eq!(sent, ["launcher.skin_tone \"medium-dark\""], "one word back from `dark`");
    let shown = a.settings.rows.iter().find(|r| r.key.path == "launcher.skin_tone").unwrap();
    assert_eq!(shown.value, "medium-dark");
}

#[test]
fn wallpaper_folder_accepts_a_tilde_path() {
    let (mut a, fake, backends) = rig(Page::Launcher, body());
    focus(&mut a, "launcher.wallpaper.dir");
    key_(&mut a, KeyCode::Enter);
    let Overlay::SettingText(t) = &a.overlay else { panic!("the text box: {:?}", a.overlay) };
    assert_eq!(t.text, "~/Pictures", "a path, `~/` kept as it is written");
    for c in "/Walls".chars() {
        key_(&mut a, KeyCode::Char(c));
    }
    key_(&mut a, KeyCode::Enter);
    crate::app::center::tabs::settings::testing::pump(&mut a, &backends);
    assert!(fake.asks().contains(&"set launcher.wallpaper.dir \"~/Pictures/Walls\"".to_string()), "{:?}", fake.asks());
    assert_eq!(a.overlay, Overlay::None);
}
