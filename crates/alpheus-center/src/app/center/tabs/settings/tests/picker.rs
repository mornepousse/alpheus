//! The rules' picker and the rule rows: the history's apps then `Other…`, a picked app stored as
//! the daemon names it, the action and the urgency chosen on the new rule's row.

use super::super::testing::{app, body, pump, rig, set};
use super::super::*;
use crate::app::center::App;
use crate::app::center::tabs::settings::edit;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::run::worker::op::Op;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use alpheus_common::wire::settings::origin::Origin;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

const RULES: &str = "notifications.rules";

fn press(a: &mut App, code: KeyCode, mods: KeyModifiers) {
    a.on_key(KeyEvent::new(code, mods), Instant::now());
}

fn key_(a: &mut App, code: KeyCode) {
    press(a, code, KeyModifiers::NONE);
}

fn focus(a: &mut App, item: SettingItem) {
    a.focus = a.items().iter().position(|i| *i == Item::Setting(item.clone())).unwrap_or_else(|| panic!("{item:?} is not on the page"));
}

fn sets(a: &mut App) -> Vec<String> {
    a.take_requests()
        .into_iter()
        .filter_map(|r| match r {
            crate::run::worker::request::Request::Do(Op::Settings(SettingsOp::Set { key, value })) => Some(format!("{key} {value}")),
            _ => None,
        })
        .collect()
}

/// The Notifications page with the rules list open, over `rules` and a history of `apps`.
fn page(rules: &str, apps: &[&str]) -> App {
    let mut b = body();
    set(&mut b, RULES, Origin::Saved, rules, None);
    let mut a = app(b);
    a.settings.set_page(Page::Notifications);
    a.settings.apps = apps.iter().map(|s| s.to_string()).collect();
    focus(&mut a, SettingItem::Row(RULES));
    key_(&mut a, KeyCode::Enter);
    a
}

#[test]
fn rules_read_and_print_as_the_daemon_words_them() {
    let raw =
        r#"[{ action = "mute", app = "Fictional Chat" }, { app = "Example, \"Mail\"", urgency = "low" }, { action = "drop", app = "x}" }]"#;
    let rules = rules::of(raw);
    assert_eq!(rules.len(), 3);
    assert_eq!((rules[0].app.as_str(), rules[0].action.as_deref(), rules[0].urgency.as_deref()), ("Fictional Chat", Some("mute"), None));
    assert_eq!((rules[1].app.as_str(), rules[1].action.as_deref(), rules[1].urgency.as_deref()), ("Example, \"Mail\"", None, Some("low")));
    assert_eq!(rules[2].app, "x}", "braces inside a name");
    assert_eq!(rules::of(&rules::value(&rules)), rules, "what is printed reads back the same");
    assert!(rules::of("[]").is_empty() && rules::of("nonsense").is_empty());
}

#[test]
fn picker_lists_the_apps_then_other() {
    let mut a = page("[]", &["Fictional Chat", "Example Mail"]);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    let Overlay::AppPicker(p) = &a.overlay else { panic!("the picker opens") };
    assert_eq!(p.labels(), ["Fictional Chat", "Example Mail", "Other…"], "newest first, Other… last");
    assert!(
        a.take_requests().iter().any(|r| matches!(r, crate::run::worker::request::Request::Do(Op::Settings(SettingsOp::Apps)))),
        "the daemon is asked again"
    );
}

#[test]
fn the_daemons_answer_fills_a_picker_that_waited_for_it() {
    let (mut a, fake, b) = rig(Page::Notifications, body());
    *fake.apps.lock().unwrap() = vec!["Fictional Chat".into()];
    focus(&mut a, SettingItem::Row(RULES));
    key_(&mut a, KeyCode::Enter);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(picker_labels(&a), ["Other…"], "nothing yet");
    pump(&mut a, &b);
    assert_eq!(picker_labels(&a), ["Fictional Chat", "Other…"]);
}

fn picker_labels(a: &App) -> Vec<String> {
    let Overlay::AppPicker(p) = &a.overlay else { panic!("the picker is open") };
    p.labels()
}

#[test]
fn empty_history_shows_only_other() {
    let mut a = page("[]", &[]);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    assert_eq!(picker_labels(&a), ["Other…"]);
    key_(&mut a, KeyCode::Down);
    key_(&mut a, KeyCode::Up);
    assert_eq!(picker_labels(&a), ["Other…"], "the cursor stays on the one row");
}

#[test]
fn other_opens_the_text_box() {
    let mut a = page("[]", &["Fictional Chat"]);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    key_(&mut a, KeyCode::Down);
    key_(&mut a, KeyCode::Enter);
    let Overlay::SettingText(t) = &a.overlay else { panic!("the text box opens") };
    assert_eq!((t.key.path, t.target, t.text.as_str()), (RULES, edit::target::Target::Add, ""));
    for c in "Example Mail".chars() {
        key_(&mut a, KeyCode::Char(c));
    }
    key_(&mut a, KeyCode::Enter);
    assert_eq!(
        sets(&mut a),
        [format!("{RULES} [{{ action = \"mute\", app = \"Example Mail\" }}]")],
        "a rule of its own, muted until changed"
    );
}

#[test]
fn esc_closes_the_picker_and_sends_nothing() {
    let mut a = page("[]", &["Fictional Chat"]);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    a.take_requests();
    key_(&mut a, KeyCode::Esc);
    assert!(matches!(a.overlay, Overlay::None));
    assert!(sets(&mut a).is_empty());
}

#[test]
fn a_new_rule_then_takes_its_action_and_urgency() {
    let mut a = page(r#"[{ action = "mute", app = "Example Mail" }]"#, &["Fictional Chat"]);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    a.take_requests();
    key_(&mut a, KeyCode::Enter); // Fictional Chat
    assert!(matches!(a.overlay, Overlay::None));
    assert_eq!(
        sets(&mut a),
        [format!("{RULES} [{{ action = \"mute\", app = \"Example Mail\" }}, {{ action = \"mute\", app = \"Fictional Chat\" }}]")]
    );
    assert_eq!(a.focused(), Some(Item::Setting(SettingItem::Entry(RULES, 1))), "the cursor is on the new rule");
    // The action: → goes to drop; ← back through mute to none, which a rule alone cannot be.
    key_(&mut a, KeyCode::Right);
    assert_eq!(
        sets(&mut a),
        [format!("{RULES} [{{ action = \"mute\", app = \"Example Mail\" }}, {{ action = \"drop\", app = \"Fictional Chat\" }}]")]
    );
    key_(&mut a, KeyCode::Enter);
    assert!(sets(&mut a).is_empty(), "drop takes no urgency");
    key_(&mut a, KeyCode::Left);
    sets(&mut a);
    // The urgency: Enter cycles low, normal, critical, none.
    let mut seen = Vec::new();
    for _ in 0..4 {
        key_(&mut a, KeyCode::Enter);
        seen.extend(sets(&mut a).iter().map(|s| rules::of(s.strip_prefix(&format!("{RULES} ")).unwrap())[1].urgency.clone()));
    }
    assert_eq!(seen, [Some("low".into()), Some("normal".into()), Some("critical".into()), None]);
    // Going to drop clears the urgency it cannot have.
    key_(&mut a, KeyCode::Enter);
    sets(&mut a);
    key_(&mut a, KeyCode::Right);
    let after = sets(&mut a);
    let rule = &rules::of(after[0].strip_prefix(&format!("{RULES} ")).unwrap())[1];
    assert_eq!((rule.action.as_deref(), rule.urgency.as_deref()), (Some("drop"), None));
}

#[test]
fn a_rule_with_only_an_urgency_never_loses_it_to_the_action() {
    let mut a = page(r#"[{ app = "Example Mail", urgency = "low" }]"#, &[]);
    focus(&mut a, SettingItem::Entry(RULES, 0));
    key_(&mut a, KeyCode::Left);
    assert!(sets(&mut a).is_empty(), "already without an action");
    key_(&mut a, KeyCode::Enter);
    key_(&mut a, KeyCode::Enter);
    key_(&mut a, KeyCode::Enter);
    let urgencies: Vec<_> =
        sets(&mut a).iter().map(|s| rules::of(s.strip_prefix(&format!("{RULES} ")).unwrap())[0].urgency.clone()).collect();
    assert_eq!(urgencies, [Some("normal".into()), Some("critical".into()), Some("low".into())], "none is skipped: the rule would be empty");
}

#[test]
fn rules_delete_and_move_as_a_free_ordered_list() {
    let mut a = page(r#"[{ action = "mute", app = "A" }, { action = "drop", app = "B" }, { app = "C", urgency = "low" }]"#, &[]);
    focus(&mut a, SettingItem::Entry(RULES, 1));
    press(&mut a, KeyCode::Down, KeyModifiers::SHIFT);
    let sent = sets(&mut a);
    let order: Vec<_> = rules::of(sent[0].strip_prefix(&format!("{RULES} ")).unwrap()).into_iter().map(|r| r.app).collect();
    assert_eq!(order, ["A", "C", "B"], "first match wins: the order is the rules'");
    assert_eq!(a.focused(), Some(Item::Setting(SettingItem::Entry(RULES, 2))));
    key_(&mut a, KeyCode::Delete);
    let sent = sets(&mut a);
    let order: Vec<_> = rules::of(sent[0].strip_prefix(&format!("{RULES} ")).unwrap()).into_iter().map(|r| r.app).collect();
    assert_eq!(order, ["A", "C"], "B was under the cursor after the move");
}

#[test]
fn the_add_row_is_dim_at_32_rules() {
    let many: Vec<String> = (0..32).map(|i| format!("{{ action = \"mute\", app = \"App {i}\" }}")).collect();
    let mut a = page(&format!("[{}]", many.join(", ")), &[]);
    focus(&mut a, SettingItem::Add(RULES));
    key_(&mut a, KeyCode::Enter);
    assert!(matches!(a.overlay, Overlay::None), "no picker past the daemon's cap");
}
