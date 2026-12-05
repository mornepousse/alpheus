//! Tests of the shell's pure parts: the keys, what a key means on each kind of card, the view.

use super::*;
use crate::card::Body;
use crate::field::Echo;

#[test]
fn key_of_maps_enter_escape_tab_backspace_and_text() {
    assert!(matches!(key_of(Keysym::Return, Some("\r")), Some(Key::Enter)));
    assert!(matches!(key_of(Keysym::KP_Enter, None), Some(Key::Enter)));
    assert!(matches!(key_of(Keysym::Escape, Some("\u{1b}")), Some(Key::Escape)));
    assert!(matches!(key_of(Keysym::Tab, Some("\t")), Some(Key::Tab)));
    assert!(matches!(key_of(Keysym::ISO_Left_Tab, None), Some(Key::Tab)));
    assert!(matches!(key_of(Keysym::BackSpace, Some("\u{8}")), Some(Key::Backspace)));
    assert!(matches!(key_of(Keysym::a, Some("é")), Some(Key::Text('é'))), "the first char of what was typed");
    assert!(key_of(Keysym::Shift_L, None).is_none(), "a modifier types nothing");
    assert!(key_of(Keysym::a, Some("")).is_none());
}

#[test]
fn next_of_action_cancels_a_confirm_card_on_escape() {
    let mut f = Field::new();
    assert_eq!(action_of(BodyKind::Confirm, Key::Escape, &mut f, 1), Action::Cancel);
}

#[test]
fn next_of_action_submits_a_confirm_card_on_enter() {
    // Nothing was asked: on a field card Enter would do nothing, on a confirmation it answers.
    let mut f = Field::new();
    assert_eq!(action_of(BodyKind::Confirm, Key::Enter, &mut f, 1), Action::Submit);
    assert_eq!(action_of(BodyKind::Field, Key::Enter, &mut f, 1), Action::None);
}

#[test]
fn a_confirm_card_takes_no_text() {
    let mut f = Field::new();
    for key in [Key::Text('a'), Key::Backspace, Key::Tab] {
        assert_eq!(action_of(BodyKind::Confirm, key, &mut f, 2), Action::None);
    }
    assert!(f.secret().is_empty(), "nothing typed on a confirmation reaches the buffer");
}

#[test]
fn a_field_card_hands_keys_to_the_field() {
    let mut f = Field::new();
    f.ask("Password: ".into(), Echo::Hidden);
    assert_eq!(action_of(BodyKind::Field, Key::Text('a'), &mut f, 1), Action::Redraw);
    assert_eq!(f.secret(), b"a");
    assert_eq!(action_of(BodyKind::Field, Key::Tab, &mut f, 2), Action::NextUser);
    assert_eq!(action_of(BodyKind::Field, Key::Escape, &mut f, 1), Action::Cancel);
    assert_eq!(action_of(BodyKind::Field, Key::Enter, &mut f, 1), Action::Submit);
}

fn owned(kind: BodyKind) -> OwnedView {
    OwnedView {
        title: "Title".into(),
        message: "Message".into(),
        users: vec!["one".into(), "two".into()],
        chosen: 1,
        kind,
        keys: "Keys".into(),
    }
}

#[test]
fn owned_view_lends_its_text_and_the_field() {
    let mut f = Field::new();
    f.notice(crate::field::Notice::Info("note".into()));
    let o = owned(BodyKind::Field);
    let v = o.view(&f);
    assert_eq!((v.title, v.message, v.keys, v.chosen), ("Title", "Message", "Keys", 1));
    assert_eq!(v.users, ["one", "two"]);
    assert!(v.notice.is_some(), "the field's notice");
    assert!(matches!(v.body, Body::Field(_)));
    let c = owned(BodyKind::Confirm);
    assert!(matches!(c.view(&f).body, Body::Confirm));
}
