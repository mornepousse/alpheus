use super::super::super::testing::{app, body, set};
use super::super::super::{SettingItem, SettingsOp};
use crate::app::worker::{Op, Request};
use crate::app::{App, Item};
use alpheus_common::settings::keys::Page;
use alpheus_common::wire::settings::{Origin, SettingsBody};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

const HOURS: &str = r#"{ from = "22:00", temperature = 4000, to = "06:30" }"#;
const SUN: &str = "{ latitude = 48.9, longitude = 2.3, temperature = 3500 }";

/// The Automations page over `b`, every module the page's rows depend on in `modules`.
fn page(mut b: SettingsBody) -> App {
    set(&mut b, "modules", Origin::Default, r#"["battery", "displays", "timer"]"#, None);
    let mut a = app(b);
    a.settings.set_page(Page::Automations);
    a
}

fn key_(a: &mut App, code: KeyCode) {
    a.on_key(KeyEvent::new(code, KeyModifiers::NONE), Instant::now());
}

fn focus(a: &mut App, item: SettingItem) {
    a.focus = a.items().iter().position(|i| *i == Item::Setting(item.clone())).unwrap_or_else(|| panic!("{item:?} is not on the page"));
}

fn sent(a: &mut App) -> Vec<String> {
    a.take_requests()
        .into_iter()
        .map(|r| match r {
            Request::Do(Op::Settings(SettingsOp::Set { key, value })) => format!("set {key} {value}"),
            Request::Do(Op::Settings(SettingsOp::Check { key, value })) => format!("check {key} {value}"),
            other => format!("{other:?}"),
        })
        .collect()
}

fn row<'a>(a: &'a App, path: &str) -> &'a crate::app::settings::RowView {
    a.settings.rows.iter().find(|r| r.key.path == path).unwrap_or_else(|| panic!("{path} is a row of the page"))
}

#[test]
fn night_light_group_off_hours_sun() {
    // Off: the row says so, and the group opens on the mode alone.
    let mut b = body();
    set(&mut b, "auto.night_light", Origin::Default, "false", None);
    let mut a = page(b);
    assert_eq!(row(&a, "auto.night_light").value, "off");
    a.settings.open = Some("auto.night_light");
    assert_eq!(a.settings.entry("auto.night_light", 1), None, "off has no From, To, Latitude");
    // Hours: From and To, and the one temperature; no place.
    let mut b = body();
    set(&mut b, "auto.night_light", Origin::Saved, HOURS, None);
    let mut a = page(b);
    a.settings.open = Some("auto.night_light");
    let texts: Vec<String> = (0..5).filter_map(|i| a.settings.entry("auto.night_light", i)).map(|e| e.text).collect();
    assert_eq!(texts, ["Mode         hours", "From         22:00", "To           06:30", "Temperature  4000 K"]);
    assert_eq!(row(&a, "auto.night_light").value, "22:00 → 06:30 · 4000 K");
    // Sun: the place instead of the hours.
    let mut b = body();
    set(&mut b, "auto.night_light", Origin::Saved, SUN, None);
    let mut a = page(b);
    a.settings.open = Some("auto.night_light");
    let texts: Vec<String> = (0..5).filter_map(|i| a.settings.entry("auto.night_light", i)).map(|e| e.text).collect();
    assert_eq!(texts, ["Mode         sun", "Latitude     48.90", "Longitude    2.30", "Temperature  3500 K"]);
}

#[test]
fn a_field_is_saved_with_the_whole_value() {
    let mut b = body();
    set(&mut b, "auto.night_light", Origin::Saved, HOURS, None);
    let mut a = page(b);
    focus(&mut a, SettingItem::Row("auto.night_light"));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(a.settings.open, Some("auto.night_light"), "Enter opens the group");
    // → on From steps it a quarter of an hour; the value carries from, to and the temperature together.
    focus(&mut a, SettingItem::Entry("auto.night_light", 1));
    key_(&mut a, KeyCode::Right);
    assert_eq!(sent(&mut a), [r#"set auto.night_light { from = "22:15", temperature = 4000, to = "06:30" }"#]);
    // Enter on the mode moves it on: hours become the sun, the hours gone from the value.
    focus(&mut a, SettingItem::Entry("auto.night_light", 0));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["set auto.night_light { latitude = 0.00, longitude = 0.00, temperature = 4000 }"]);
}

#[test]
fn enter_on_a_field_opens_the_text_box_for_an_exact_value() {
    let mut b = body();
    set(&mut b, "auto.night_light", Origin::Saved, SUN, None);
    let mut a = page(b);
    a.settings.open = Some("auto.night_light");
    focus(&mut a, SettingItem::Entry("auto.night_light", 1));
    key_(&mut a, KeyCode::Enter);
    let crate::app::Overlay::SettingText(t) = &a.overlay else { panic!("the box opens") };
    assert_eq!(t.text, "48.90");
    for _ in 0..5 {
        key_(&mut a, KeyCode::Backspace);
    }
    for c in "-12.5".chars() {
        key_(&mut a, KeyCode::Char(c));
    }
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["set auto.night_light { latitude = -12.50, longitude = 2.30, temperature = 3500 }"]);
}

#[test]
fn trusted_wifi_hidden_without_shield() {
    let mut b = body();
    b.shield = false;
    let a = page(b);
    assert!(a.settings.rows.iter().all(|r| r.key.path != "auto.shield.trusted_wifi"));
    assert!(page(body()).settings.rows.iter().any(|r| r.key.path == "auto.shield.trusted_wifi"));
}

#[test]
fn dictation_limit_dim_without_stt() {
    let mut b = body();
    b.stt = false;
    let a = page(b);
    assert_eq!(row(&a, "voice.max_seconds").dim, Some("[voice] stt is not set in bar.toml"), "the reason is the hint");
    assert_eq!(row(&page(body()), "voice.max_seconds").dim, None);
}

#[test]
fn rows_of_a_module_that_is_not_there_say_so() {
    let mut b = body();
    set(&mut b, "modules", Origin::Default, r#"["clock"]"#, None);
    let mut a = app(b);
    a.settings.set_page(Page::Automations);
    for (path, module) in
        [("timer.work", "timer"), ("timer.rounds", "timer"), ("displays.auto", "displays"), ("battery.charge_limit", "battery")]
    {
        let why = row(&a, path).dim.unwrap_or_else(|| panic!("{path} is dim"));
        assert!(why.contains(module), "{path}: {why}");
    }
    assert_eq!(row(&a, "clipboard.enabled").dim, None, "the clipboard needs no module");
    assert_eq!(row(&page(body()), "timer.work").dim, None);
}

#[test]
fn power_saver_zero_reads_off() {
    let mut b = body();
    set(&mut b, "auto.power_saver", Origin::Default, "0", None);
    assert_eq!(row(&page(b), "auto.power_saver").value, "off");
    let mut b = body();
    set(&mut b, "auto.power_saver", Origin::Saved, "20", None);
    assert_eq!(row(&page(b), "auto.power_saver").value, "20");
}

#[test]
fn an_unset_charge_limit_reads_unset_and_the_arrows_pick_a_word() {
    let mut b = body();
    set(&mut b, "battery.charge_limit", Origin::Default, "\"\"", None);
    let mut a = page(b);
    assert_eq!(row(&a, "battery.charge_limit").value, "unset");
    focus(&mut a, SettingItem::Row("battery.charge_limit"));
    key_(&mut a, KeyCode::Right);
    key_(&mut a, KeyCode::Enter);
    assert_eq!(sent(&mut a), ["check battery.charge_limit true"], "on, asked about first (it restarts)");
}
