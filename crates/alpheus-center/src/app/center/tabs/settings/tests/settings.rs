//! Tests of the Settings tab: its pages, its rows, its boxes and its questions, over `FakeSettings`.

use crate::app::center::App;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::settings::testing::{app, body, pump, rig, set};
use crate::backends::settings::verdict::Verdict;
use crate::run::worker::domain::Domain;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::state::tab::Tab;
use alpheus_common::backends::daemon::NOT_RUNNING;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::origin::Origin;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

fn press(a: &mut App, code: KeyCode, mods: KeyModifiers) {
    a.on_key(KeyEvent::new(code, mods), Instant::now());
}

fn key_(a: &mut App, code: KeyCode) {
    press(a, code, KeyModifiers::NONE);
}

fn type_(a: &mut App, text: &str) {
    for c in text.chars() {
        key_(a, KeyCode::Char(c));
    }
}

/// Puts the cursor on `item`.
fn focus(a: &mut App, item: SettingItem) {
    a.focus = a.items().iter().position(|i| *i == Item::Setting(item.clone())).unwrap_or_else(|| panic!("{item:?} is not on the page"));
}

fn row_at(path: &'static str) -> SettingItem {
    SettingItem::Row(path)
}

/// The sets and resets the app has queued, as the daemon's fake would note them.
fn sent(a: &mut App) -> Vec<String> {
    a.take_requests()
        .into_iter()
        .map(|r| match r {
            Request::Do(Op::Settings(SettingsOp::Set { key, value })) => format!("set {key} {value}"),
            Request::Do(Op::Settings(SettingsOp::Check { key, value })) => format!("check {key} {value}"),
            Request::Do(Op::Settings(SettingsOp::Reset(key))) => format!("reset {key}"),
            Request::Do(Op::Settings(SettingsOp::ResetPage(p))) => format!("reset-page {}", p.slug()),
            Request::Do(Op::Settings(SettingsOp::CheckReset(key))) => format!("check-reset {key}"),
            Request::Do(Op::Settings(SettingsOp::CheckResetPage(p))) => format!("check-reset-page {}", p.slug()),
            Request::Do(Op::Settings(SettingsOp::Toml(p))) => format!("toml {}", p.slug()),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn settings_slug_and_aliases_open_the_tab() {
    for name in ["settings", "prefs", "Preferences"] {
        assert_eq!(Tab::from_slug(name), Some(Tab::Settings), "{name}");
    }
    assert_eq!(Tab::Settings.index(), 8);
    assert_eq!(crate::state::tab_spec::digit(Tab::Settings.index()), Some("9"));
    let mut a = crate::app::center::testing::ready_app();
    key_(&mut a, KeyCode::Char('9'));
    assert_eq!(a.tab, Tab::Settings, "key 9 opens it");
}

#[test]
fn page_rail_and_ctrl_page_keys_change_page() {
    let mut a = app(body());
    assert_eq!(a.settings.page, Page::Bar);
    focus(&mut a, row_at("modules"));
    key_(&mut a, KeyCode::Right);
    assert_eq!(a.settings.page, Page::Launcher, "→ on a row that does not use it changes page");
    press(&mut a, KeyCode::PageUp, KeyModifiers::CONTROL);
    press(&mut a, KeyCode::PageUp, KeyModifiers::CONTROL);
    assert_eq!(a.settings.page, Page::Bar, "stops at the first");
    focus(&mut a, row_at("modules"));
    key_(&mut a, KeyCode::Left);
    assert_eq!(a.settings.page, Page::Bar, "← at the first page stays");
    // From anywhere in the tab, over a slider too (where ← and → step).
    focus(&mut a, row_at("height"));
    press(&mut a, KeyCode::PageDown, KeyModifiers::CONTROL);
    assert_eq!((a.settings.page, a.focus), (Page::Launcher, 0), "the cursor goes back to the top");
    press(&mut a, KeyCode::PageDown, KeyModifiers::CONTROL);
    press(&mut a, KeyCode::PageDown, KeyModifiers::CONTROL);
    press(&mut a, KeyCode::PageDown, KeyModifiers::CONTROL);
    assert_eq!(a.settings.page, Page::Automations, "stops at the last");
    press(&mut a, KeyCode::PageUp, KeyModifiers::CONTROL);
    assert_eq!(a.settings.page, Page::Notifications);
    // A slider's arrows step, they do not turn the page.
    focus(&mut a, row_at("notifications.width"));
    key_(&mut a, KeyCode::Right);
    assert_eq!(a.settings.page, Page::Notifications);
    assert_eq!(sent(&mut a), ["set notifications.width 25"]);
}

#[test]
fn the_tab_reads_settings_when_shown_and_never_on_a_period() {
    assert_eq!(Tab::Settings.refresh(), None);
    assert_eq!(Tab::Settings.domains(), &[Domain::Settings]);
    let t0 = Instant::now();
    let mut a = crate::app::center::testing::ready_app();
    a.take_requests();
    a.go_tab(Tab::Settings, t0);
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Settings])]);
    for secs in [1, 5, 60, 3600] {
        a.on_tick(t0 + Duration::from_secs(secs));
    }
    assert!(a.take_requests().is_empty(), "nothing is read again on a tick");
    key_(&mut a, KeyCode::F(5));
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Settings])], "F5 reads it");
}

#[test]
fn a_page_opens_from_the_command_line_and_an_unknown_one_opens_the_first() {
    let mut a = app(body());
    a.open_settings_page(Page::Notifications);
    assert_eq!(a.settings.page, Page::Notifications);
    a.open_settings_page(Page::Appearance);
    assert_eq!(a.settings.page, Page::Notifications, "Appearance is not a page of this tab");
}

#[test]
fn a_page_shows_the_rows_of_its_keys_in_the_tables_order() {
    let a = app(body());
    let paths: Vec<&str> = a.settings.rows.iter().map(|r| r.key.path).collect();
    let want: Vec<&str> = alpheus_common::settings::keys::on_page(Page::Bar).map(|k| k.path).collect();
    assert_eq!(paths, want);
    // Trusted Wi-Fi is hidden without a configured `[shield]`.
    let mut b = body();
    b.shield = false;
    let mut a = app(b);
    a.settings.set_page(Page::Automations);
    assert!(a.settings.rows.iter().all(|r| r.key.path != "auto.shield.trusted_wifi"));
}

#[test]
fn no_daemon_leaves_the_tab_with_no_row() {
    let (mut a, fake, b) = rig(Page::Bar, body());
    *fake.next_error.lock().unwrap() = Some(NOT_RUNNING.into());
    a.settings.body = Loadable::Loading;
    a.go_tab(Tab::Home, Instant::now());
    a.go_tab(Tab::Settings, Instant::now());
    pump(&mut a, &b);
    assert_eq!(a.settings.body, Loadable::Failed(NOT_RUNNING.into()));
    assert!(a.items().is_empty());
    let _ = Update::Settings(Err(String::new()));
}

#[test]
fn switch_toggles_with_enter_and_space() {
    let mut a = app(body());
    focus(&mut a, row_at("clock.calendar"));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["set clock.calendar true"]);
    assert_eq!(a.settings.rows.iter().find(|r| r.key.path == "clock.calendar").unwrap().value, "on", "shown at once");
    key_(&mut a, KeyCode::Char(' '));
    assert_eq!(sent(&mut a), ["set clock.calendar false"], "Space flips it back from what the row shows");
}

#[test]
fn steps_held_on_a_slider_send_consecutive_values() {
    let mut b = body();
    set(&mut b, "height", Origin::File, "22", None);
    let mut a = app(b.clone());
    focus(&mut a, row_at("height"));
    let at = a.focus;
    for _ in 0..3 {
        key_(&mut a, KeyCode::Right);
    }
    assert_eq!(sent(&mut a), ["set height 23", "set height 24", "set height 25"]);
    // The daemon's reply to the first read is the old body: the selection does not move.
    a.on_update(Update::Settings(Ok(b)), Instant::now());
    assert_eq!(a.focus, at);
    assert_eq!(a.focused(), Some(Item::Setting(row_at("height"))));
}

#[test]
fn chooser_moves_with_arrows_and_saves_on_enter() {
    let mut a = app(body());
    a.settings.set_page(Page::Launcher);
    focus(&mut a, row_at("launcher.skin_tone"));
    key_(&mut a, KeyCode::Right);
    key_(&mut a, KeyCode::Right);
    assert!(sent(&mut a).is_empty(), "arrows only move it");
    let shown = a.settings.rows.iter().find(|r| r.key.path == "launcher.skin_tone").unwrap();
    assert_eq!((shown.value.as_str(), shown.tag), ("medium-light", Some("Enter to use")));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["set launcher.skin_tone \"medium-light\""]);
}

#[test]
fn text_box_keeps_its_text_and_shows_the_refusal() {
    let (mut a, fake, b) = rig(Page::Bar, body());
    focus(&mut a, row_at("font.family"));
    key_(&mut a, KeyCode::Enter);
    let Overlay::SettingText(t) = &a.overlay else { panic!("no box: {:?}", a.overlay) };
    assert_eq!(t.text, "Example Sans");
    type_(&mut a, "!");
    *fake.next_error.lock().unwrap() = Some("font.family: not a font".into());
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &b);
    let Overlay::SettingText(t) = &a.overlay else { panic!("the box closed on a refusal") };
    assert_eq!((t.text.as_str(), t.error.as_deref(), t.waiting), ("Example Sans!", Some("font.family: not a font"), false));
    assert_eq!(fake.asks().last().map(String::as_str), Some("list"), "the rows were read again");
    // Typing clears the refusal, Enter sends again, and an answer closes the box.
    key_(&mut a, KeyCode::Backspace);
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &b);
    assert_eq!(a.overlay, Overlay::None);
    assert!(fake.asks().contains(&"set font.family \"Example Sans\"".to_string()), "{:?}", fake.asks());
}

#[test]
fn ctrl_u_clears_and_esc_cancels() {
    let mut a = app(body());
    focus(&mut a, row_at("font.family"));
    key_(&mut a, KeyCode::Enter);
    press(&mut a, KeyCode::Char('u'), KeyModifiers::CONTROL);
    let Overlay::SettingText(t) = &a.overlay else { panic!() };
    assert_eq!(t.text, "");
    type_(&mut a, "abc");
    key_(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    assert!(sent(&mut a).is_empty());
}

fn fallback_app() -> App {
    let mut b = body();
    set(&mut b, "font.fallback", Origin::File, "[\"Example A\", \"Example B\", \"Example C\"]", None);
    let mut a = app(b);
    focus(&mut a, row_at("font.fallback"));
    key_(&mut a, KeyCode::Enter); // opens the list
    a
}

#[test]
fn shift_arrows_move_a_row_and_save_the_list_once() {
    let mut a = fallback_app();
    focus(&mut a, SettingItem::Entry("font.fallback", 1));
    let at = a.focus;
    press(&mut a, KeyCode::Down, KeyModifiers::SHIFT);
    assert_eq!(sent(&mut a), ["set font.fallback [\"Example A\", \"Example C\", \"Example B\"]"], "one set, the whole list");
    assert_eq!(a.focus, at + 1, "the cursor follows the row");
    press(&mut a, KeyCode::Up, KeyModifiers::SHIFT);
    assert_eq!(sent(&mut a), ["set font.fallback [\"Example A\", \"Example B\", \"Example C\"]"], "from where the row went");
}

#[test]
fn a_row_at_the_top_does_not_move_up() {
    let mut a = fallback_app();
    focus(&mut a, SettingItem::Entry("font.fallback", 0));
    press(&mut a, KeyCode::Up, KeyModifiers::SHIFT);
    assert!(sent(&mut a).is_empty());
    focus(&mut a, SettingItem::Entry("font.fallback", 2));
    press(&mut a, KeyCode::Down, KeyModifiers::SHIFT);
    assert!(sent(&mut a).is_empty(), "nor the last one down");
}

#[test]
fn fixed_word_lists_toggle_each_word() {
    let (mut a, fake, b) = rig(Page::Bar, body());
    focus(&mut a, row_at("resources.show"));
    key_(&mut a, KeyCode::Enter);
    // `cpu` and `memory` are on: toggling `cpu` off, then `net` on.
    focus(&mut a, SettingItem::Entry("resources.show", 0));
    key_(&mut a, KeyCode::Char(' '));
    pump(&mut a, &b);
    assert_eq!(
        fake.asks().iter().filter(|l| l.starts_with("set") || l.starts_with("check")).collect::<Vec<_>>(),
        ["check resources.show [\"memory\"]", "set resources.show [\"memory\"]"]
    );
    // Shift on an off word does nothing: it has no place in the order.
    a.take_requests();
    focus(&mut a, SettingItem::Entry("resources.show", 2));
    press(&mut a, KeyCode::Up, KeyModifiers::SHIFT);
    assert!(sent(&mut a).is_empty());
}

#[test]
fn add_and_delete_on_free_lists() {
    let mut a = fallback_app();
    focus(&mut a, SettingItem::Add("font.fallback"));
    key_(&mut a, KeyCode::Enter);
    type_(&mut a, "Example D");
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["set font.fallback [\"Example A\", \"Example B\", \"Example C\", \"Example D\"]"]);
    a.overlay = Overlay::None;
    focus(&mut a, SettingItem::Entry("font.fallback", 1));
    key_(&mut a, KeyCode::Delete);
    assert_eq!(sent(&mut a), ["set font.fallback [\"Example A\", \"Example C\"]"]);
    focus(&mut a, SettingItem::Entry("font.fallback", 0));
    key_(&mut a, KeyCode::Char('x'));
    assert_eq!(sent(&mut a), ["set font.fallback [\"Example C\"]"], "from what the row shows after the first");
}

#[test]
fn the_add_row_is_dim_at_the_cap() {
    let mut b = body();
    set(&mut b, "resources.disk_mounts", Origin::File, "[\"/\", \"/home\", \"/data\", \"/srv\"]", None);
    let mut a = app(b);
    focus(&mut a, row_at("resources.disk_mounts"));
    key_(&mut a, KeyCode::Enter);
    focus(&mut a, SettingItem::Add("resources.disk_mounts"));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::None, "four mounts is the most");
}

#[test]
fn r_resets_the_selected_saved_row_only() {
    let mut b = body();
    set(&mut b, "height", Origin::Saved, "30", None);
    let mut a = app(b);
    focus(&mut a, row_at("height"));
    assert!(a.settings_focus_saved());
    key_(&mut a, KeyCode::Char('r'));
    assert_eq!(sent(&mut a), ["reset height"]);
    focus(&mut a, row_at("font.size"));
    assert!(!a.settings_focus_saved(), "the hint offers `r Reset` only on a saved row");
    key_(&mut a, KeyCode::Char('r'));
    assert!(sent(&mut a).is_empty(), "nothing saved, nothing asked");
}

#[test]
fn reset_this_page_asks_first() {
    let mut b = body();
    set(&mut b, "height", Origin::Saved, "30", None);
    let (mut a, fake, back) = rig(Page::Bar, b);
    focus(&mut a, SettingItem::ResetPage);
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    let Overlay::Confirm(c) = &a.overlay else { panic!("{:?}", a.overlay) };
    assert_eq!(c.action.settings_question().as_deref(), Some("Reset the bar's settings?"));
    key_(&mut a, KeyCode::Esc);
    assert!(!fake.asks().iter().any(|l| l.starts_with("reset-page")), "No sends nothing");
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    key_(&mut a, KeyCode::Right);
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["reset-page bar"]);
}

#[test]
fn a_reset_that_restarts_is_asked_in_the_restart_words_before_it_is_sent() {
    let mut b = body();
    set(&mut b, "modules", Origin::Saved, "[\"clock\"]", None);
    for page in [true, false] {
        let (mut a, fake, back) = rig(Page::Bar, b.clone());
        *fake.verdict.lock().unwrap() = Verdict::Restarts("to stop the Bluetooth reader".into());
        if page {
            focus(&mut a, SettingItem::ResetPage);
            key_(&mut a, KeyCode::Enter);
        } else {
            focus(&mut a, row_at("modules"));
            key_(&mut a, KeyCode::Char('r'));
        }
        pump(&mut a, &back);
        let asks = fake.asks();
        assert!(asks.iter().all(|l| !l.starts_with("reset ") && !l.starts_with("reset-page")), "nothing is reset yet: {asks:?}");
        let Overlay::Confirm(c) = &a.overlay else { panic!("{:?}", a.overlay) };
        let q = c.action.settings_question().unwrap();
        assert!(q.starts_with("The bar restarts to stop the Bluetooth reader."), "{q}");
        key_(&mut a, KeyCode::Esc);
        assert!(!a.settings.restarting && sent(&mut a).is_empty(), "No sends nothing");
        // Yes: sent, and the tab does not read a daemon that is going away.
        if page {
            focus(&mut a, SettingItem::ResetPage);
            key_(&mut a, KeyCode::Enter);
        } else {
            focus(&mut a, row_at("modules"));
            key_(&mut a, KeyCode::Char('r'));
        }
        pump(&mut a, &back);
        key_(&mut a, KeyCode::Right);
        key_(&mut a, KeyCode::Enter);
        assert!(a.settings.restarting);
        assert_eq!(sent(&mut a), [if page { "reset-page bar" } else { "reset modules" }]);
    }
}

#[test]
fn after_a_confirmed_restart_the_tab_reads_again_once_on_its_own() {
    let mut a = app(body());
    let now = Instant::now();
    a.settings.restarting = true;
    a.settings_done(Op::Settings(SettingsOp::Reset("modules")), Ok(()), now);
    assert_eq!(a.settings.body, Loadable::Failed(NOT_RUNNING.into()));
    a.take_requests();
    a.on_tick(now + Duration::from_millis(500));
    assert!(a.take_requests().is_empty(), "not before the daemon had time to come back");
    a.on_tick(now + Duration::from_secs(3));
    assert!(!a.take_requests().is_empty(), "the tab is read again");
    a.on_tick(now + Duration::from_secs(4));
    assert!(a.settings.reread_at.is_none(), "once");
}

#[test]
fn show_as_toml_shows_the_daemons_lines_in_the_report_view() {
    let mut b = body();
    set(&mut b, "height", Origin::Saved, "30", None);
    let (mut a, fake, back) = rig(Page::Bar, b);
    *fake.toml.lock().unwrap() = "height = 30\n".into();
    focus(&mut a, SettingItem::ShowToml);
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    let Overlay::SettingToml(v) = &a.overlay else { panic!("{:?}", a.overlay) };
    assert_eq!(v.text.as_deref(), Some("height = 30\n"));
    // `[ Copy ]` goes through `[diagnostics] copy`, a moment after the text appeared.
    let shown = v.shown_at.unwrap();
    a.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), shown);
    assert!(a.take_requests().is_empty(), "an Enter typed ahead copies nothing");
    a.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), shown + Duration::from_secs(1));
    let want = Request::Do(Op::Copy { argv: a.config.diagnostics.copy.clone().unwrap(), text: "height = 30\n".into() });
    assert_eq!(a.take_requests(), vec![want]);
    key_(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
}

#[test]
fn show_as_toml_is_dim_with_nothing_saved() {
    let mut a = app(body());
    focus(&mut a, SettingItem::ShowToml);
    key_(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::None);
    assert!(sent(&mut a).is_empty());
}

#[test]
fn a_restart_change_is_checked_then_confirmed() {
    let (mut a, fake, back) = rig(Page::Bar, body());
    *fake.verdict.lock().unwrap() = Verdict::Restarts("to start the Bluetooth reader".into());
    focus(&mut a, row_at("modules"));
    key_(&mut a, KeyCode::Enter);
    focus(&mut a, SettingItem::Entry("modules", 2)); // `bluetooth` is the third word, off
    let word = a.settings.entry("modules", 2).unwrap().text;
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    assert_eq!(fake.asks().iter().filter(|l| l.starts_with("set")).count(), 0, "nothing is saved before Yes");
    let Overlay::Confirm(c) = &a.overlay else { panic!("{:?}", a.overlay) };
    assert_eq!(
        c.action.settings_question().as_deref(),
        Some("The bar restarts to start the Bluetooth reader. Notification and clipboard histories are cleared.")
    );
    // No sends nothing.
    key_(&mut a, KeyCode::Esc);
    pump(&mut a, &back);
    assert_eq!(fake.asks().iter().filter(|l| l.starts_with("set")).count(), 0);
    // Yes sends the set.
    a.overlay = Overlay::None;
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    key_(&mut a, KeyCode::Right);
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    let asks = fake.asks();
    assert!(asks.iter().any(|l| l.starts_with("set modules") && l.contains(&word)), "{asks:?}");
}

#[test]
fn after_a_restart_the_tab_reads_again_on_the_next_refresh() {
    let (mut a, fake, back) = rig(Page::Bar, body());
    *fake.verdict.lock().unwrap() = Verdict::Restarts("to start the Bluetooth reader".into());
    focus(&mut a, row_at("modules"));
    key_(&mut a, KeyCode::Enter);
    focus(&mut a, SettingItem::Entry("modules", 2));
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    key_(&mut a, KeyCode::Right);
    key_(&mut a, KeyCode::Enter);
    pump(&mut a, &back);
    assert_eq!(a.settings.body, Loadable::Failed(NOT_RUNNING.into()), "the tab says the daemon is away for the moment it takes");
    assert!(a.settings.restarting);
    let before = fake.asks().len();
    key_(&mut a, KeyCode::F(5));
    pump(&mut a, &back);
    assert!(fake.asks().len() > before, "the next refresh reads again");
    assert!(a.settings.body.ready().is_some());
    assert!(!a.settings.restarting);
}

use crate::run::worker::op::Op;
use crate::state::loadable::Loadable;
