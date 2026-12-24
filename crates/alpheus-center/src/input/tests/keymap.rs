//! Tests of `Keymap` (`input/keymap.rs`): the default keys, the Dvorak navigation, the labels and the overrides.

use crate::config::center::keys::KeysConfig;
use crate::input::chord::Chord;
use crate::input::keymap::Keymap;
use crate::state::intent::action::Action;
use crate::state::tab::Tab;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::BTreeMap;

fn ev(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, mods)
}
fn ch(c: char) -> KeyEvent {
    ev(KeyCode::Char(c), KeyModifiers::NONE)
}

#[test]
fn the_default_keys_reach_their_actions() {
    let k = Keymap::default();
    assert_eq!(k.lookup(&ch('q')), Some(Action::Quit));
    assert_eq!(k.lookup(&ev(KeyCode::F(1), KeyModifiers::NONE)), Some(Action::Help));
    assert_eq!(k.lookup(&ev(KeyCode::Char('p'), KeyModifiers::CONTROL)), Some(Action::Palette));
    assert_eq!(k.lookup(&ch('3')), Some(Action::GoTab(Tab::Network)));
    assert_eq!(k.lookup(&ch('6')), Some(Action::GoTab(Tab::Displays)));
    assert_eq!(k.lookup(&ch('7')), Some(Action::GoTab(Tab::Appearance)));
    assert_eq!(k.lookup(&ch(' ')), Some(Action::Toggle));
    assert_eq!(k.lookup(&ev(KeyCode::Enter, KeyModifiers::NONE)), Some(Action::Activate));
    assert_eq!(k.lookup(&ch('-')), Some(Action::Decrease));
    assert_eq!(k.lookup(&ch('/')), Some(Action::Search));
    assert_eq!(k.lookup(&ch('r')), Some(Action::UnitRestart));
    assert_eq!(k.lookup(&ch('c')), Some(Action::UnitReset));
    assert_eq!(k.lookup(&ev(KeyCode::F(5), KeyModifiers::NONE)), Some(Action::Refresh));
    assert_eq!(k.lookup(&ev(KeyCode::Char('f'), KeyModifiers::CONTROL)), Some(Action::Search));
}

#[test]
fn a_shifted_key_is_told_from_its_plain_one() {
    // The terminal sends SHIFT along with "?", "+" and Shift+Tab.
    let k = Keymap::default();
    assert_eq!(k.lookup(&ev(KeyCode::Char('?'), KeyModifiers::SHIFT)), Some(Action::Help));
    assert_eq!(k.lookup(&ev(KeyCode::Char('+'), KeyModifiers::SHIFT)), Some(Action::Increase));
    assert_eq!(k.lookup(&ev(KeyCode::BackTab, KeyModifiers::SHIFT)), Some(Action::PrevTab));
}

#[test]
fn dvorak_is_off_by_default_and_can_be_enabled() {
    assert_eq!(Keymap::default().lookup(&ch('d')), None);
    assert_eq!(Keymap::default().lookup(&ch('h')), None);
    assert_eq!(Keymap::from_config(&KeysConfig::default()).unwrap().lookup(&ch('t')), None);
    assert_eq!(Keymap::defaults(true).lookup(&ch('d')), Some(Action::Left));
    assert_eq!(Keymap::defaults(true).lookup(&ch('h')), Some(Action::Down));
    assert_eq!(Keymap::defaults(true).lookup(&ch('t')), Some(Action::Up));
    assert_eq!(Keymap::defaults(true).lookup(&ch('n')), Some(Action::Right));
    assert_eq!(Keymap::defaults(false).lookup(&ch('d')), None);
}

#[test]
fn every_binding_has_a_label() {
    let k = Keymap::default();
    assert_eq!(k.label(Action::Help), "F1");
    assert_eq!(k.label(Action::Palette), "Ctrl+P");
    assert_eq!(k.label(Action::Back), "Esc");
    assert_eq!(k.label(Action::Quit), "q");
    assert_eq!(k.label(Action::Toggle), "Space");
    assert_eq!(k.label(Action::PrevTab), "Shift+Tab");
}

#[test]
fn override_and_key_theft() {
    let mut b = BTreeMap::new();
    b.insert("palette".to_string(), vec!["q".to_string()]);
    b.insert("quit".to_string(), vec!["x".to_string()]);
    let k = Keymap::from_config(&KeysConfig { dvorak_nav: true, bindings: b }).unwrap();
    assert_eq!(k.lookup(&ch('q')), Some(Action::Palette));
    assert_eq!(k.lookup(&ch('x')), Some(Action::Quit));
    assert_eq!(k.lookup(&ev(KeyCode::Char('p'), KeyModifiers::CONTROL)), None);
}

#[test]
fn override_steals_a_key_from_an_action_not_itself_overridden() {
    // Only "palette" is overridden; "quit" keeps its default elsewhere,
    // but must lose "q" to "palette".
    let mut b = BTreeMap::new();
    b.insert("palette".to_string(), vec!["q".to_string()]);
    let k = Keymap::from_config(&KeysConfig { dvorak_nav: true, bindings: b }).unwrap();
    assert_eq!(k.lookup(&ch('q')), Some(Action::Palette));
    assert!(!k.keys(Action::Quit).contains(&Chord::parse("q").unwrap()));
}

#[test]
fn an_invalid_override_is_refused_with_a_reason() {
    let mut b = BTreeMap::new();
    b.insert("fly".to_string(), vec!["v".to_string()]);
    assert!(Keymap::from_config(&KeysConfig { dvorak_nav: true, bindings: b }).unwrap_err().contains("fly"));
    let mut b = BTreeMap::new();
    b.insert("quit".to_string(), vec!["hyper+q".to_string()]);
    assert!(Keymap::from_config(&KeysConfig { dvorak_nav: true, bindings: b }).is_err());
}
