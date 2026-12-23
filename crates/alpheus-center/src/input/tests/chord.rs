//! Tests of `Chord` (`input/chord.rs`): a binding read from its text.

use crate::input::chord::Chord;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

#[test]
fn a_binding_is_parsed_from_its_text() {
    assert_eq!(Chord::parse("ctrl+p"), Ok(Chord { code: KeyCode::Char('p'), mods: KeyModifiers::CONTROL }));
    assert_eq!(Chord::parse("Ctrl+P"), Ok(Chord { code: KeyCode::Char('p'), mods: KeyModifiers::CONTROL }));
    assert_eq!(Chord::parse("shift+tab"), Ok(Chord { code: KeyCode::BackTab, mods: KeyModifiers::NONE }));
    assert_eq!(Chord::parse("+"), Ok(Chord { code: KeyCode::Char('+'), mods: KeyModifiers::NONE }));
    assert_eq!(Chord::parse("F12"), Ok(Chord { code: KeyCode::F(12), mods: KeyModifiers::NONE }));
    assert!(Chord::parse("ctrl+").is_err());
    assert!(Chord::parse("hyper+x").is_err());
    assert!(Chord::parse("foo").is_err());
    assert!(Chord::parse("").is_err());
}
