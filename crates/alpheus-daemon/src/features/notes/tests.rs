//! The pad leaf's key entry: what it answers with no pad open. The model's own key rules are in
//! `model/tests.rs`; a pad open needs a Wayland surface, so the glue's cases are the headless suite's.

use super::app::NotesApp;
use alpheus_notes::edit::notes_outcome::NotesOutcome;
use alpheus_surface::keys::mods::Mods;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

/// A key event of the compositor: `utf8` the text it types.
fn typed(text: &str) -> KeyEvent {
    KeyEvent { time: 0, raw_code: 30, keysym: Keysym::a, utf8: Some(text.into()) }
}

#[test]
fn a_key_on_a_closed_pad_answers_nothing_and_arms_nothing() {
    let mut notes = NotesApp::new();
    assert_eq!(notes.key(typed("a"), false, Mods::default()), NotesOutcome::Nothing);
    assert_eq!(notes.key(typed("a"), true, Mods::default()), NotesOutcome::Nothing, "a repeat too");
    assert!(!notes.is_armed(), "the save's clock starts at an edit, not at a key");
}
