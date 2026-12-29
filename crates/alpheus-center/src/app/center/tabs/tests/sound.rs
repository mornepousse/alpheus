//! Tests of the Sound tab's own behaviour: `m` mutes the focused node.

use crate::app::center::App;
use crate::app::center::testing::ready_app;
use crate::config::keys::KeysConfig;
use crate::input::keymap::Keymap;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::intent::action::Action;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::tab::Tab;
use alpheus_common::backends::sound::node_ref::NodeRef;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::BTreeMap;
use std::time::Instant;

fn press(a: &mut App, ch: char) {
    a.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE), Instant::now());
}

/// The Sound tab with the focus on node `id` (ready_app: outputs 64 and 116, the default; input 113).
fn on_node(id: u32) -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    a.take_requests();
    a.focus = a.items().iter().position(|i| *i == Item::Slider(SliderId::Node(id))).unwrap();
    a
}

fn muted(a: &App, id: u32) -> bool {
    a.node(id).unwrap().volume.muted
}

/// `m` on a node toggles its mute, shown at once; the defaults go by the panel's own names
/// (`@DEFAULT_AUDIO_SINK@`, `@DEFAULT_AUDIO_SOURCE@`), any other node by its id.
#[test]
fn m_mutes_the_focused_node() {
    for (id, node) in [(64, NodeRef::Id(64)), (116, NodeRef::DefaultSink), (113, NodeRef::DefaultSource)] {
        let mut a = on_node(id);
        assert!(!muted(&a, id));
        press(&mut a, 'm');
        assert_eq!(a.take_requests(), vec![Request::Do(Op::ToggleMute(node))], "node {id}");
        assert!(muted(&a, id), "shown at once");
        press(&mut a, 'm');
        assert!(!muted(&a, id), "a second press unmutes");
    }
    // On the mixer button, and on another tab, `m` does nothing.
    let mut a = on_node(64);
    a.focus = a.items().len() - 1;
    press(&mut a, 'm');
    a.go_tab(Tab::Home, Instant::now());
    a.take_requests();
    press(&mut a, 'm');
    assert!(a.take_requests().is_empty());
}

#[test]
fn a_mute_keeps_the_audio_reads_out_until_answered() {
    assert_eq!(Op::ToggleMute(NodeRef::Id(64)).domains(), &[Domain::Audio, Domain::Volume]);
    assert_eq!(Op::ToggleMute(NodeRef::DefaultSource).domains(), &[Domain::Audio]);
}

#[test]
fn m_is_bound_by_default_and_rebindable() {
    assert_eq!(Keymap::default().lookup(&KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE)), Some(Action::Mute));
    assert_eq!(Action::from_name("mute"), Some(Action::Mute));
    let mut a = on_node(64);
    let bindings = BTreeMap::from([("mute".to_string(), vec!["u".to_string()])]);
    a.keymap = Keymap::from_config(&KeysConfig { dvorak_nav: false, bindings }).unwrap();
    press(&mut a, 'm');
    assert!(a.take_requests().is_empty(), "`m` is free once `mute` is rebound");
    press(&mut a, 'u');
    assert_eq!(a.take_requests(), vec![Request::Do(Op::ToggleMute(NodeRef::Id(64)))]);
}
