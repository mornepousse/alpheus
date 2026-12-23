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
    assert!(matches!(key_of(Keysym::u, Some("\u{15}")), Some(Key::ClearLine)), "Ctrl+U");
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

/// A driver whose view lends its own text: nothing is copied to draw a card.
struct Lender {
    message: String,
    users: Vec<String>,
    confirm: bool,
}

impl Driver for Lender {
    fn view<'a>(&'a self, field: &'a Field) -> View<'a> {
        View {
            title: "Title",
            message: &self.message,
            users: &self.users,
            chosen: 1,
            notice: field.notice_ref(),
            body: if self.confirm { Body::Confirm } else { Body::Field(field.view()) },
            keys: "Keys",
        }
    }
    fn action(&mut self, _: Action, _: &mut Field) -> Next {
        Next::Stay
    }
}

#[test]
fn kind_of_reads_the_body_a_driver_lends() {
    let f = Field::new();
    let mut d = Lender { message: "Message".into(), users: vec!["one".into(), "two".into()], confirm: false };
    let v = d.view(&f);
    assert_eq!((v.message, v.users.len()), ("Message", 2));
    assert_eq!(kind_of(&v.body), BodyKind::Field);
    d.confirm = true;
    assert_eq!(kind_of(&d.view(&f).body), BodyKind::Confirm);
}

#[test]
fn wipe_text_zeroes_the_typed_text_in_place() {
    let mut text = Some(String::from("hunter2"));
    let ptr = text.as_ref().unwrap().as_ptr();
    wipe_text(&mut text);
    let s = text.as_ref().expect("the String stays, only its bytes are zeroed");
    assert_eq!(s.as_ptr(), ptr, "the same heap buffer, not a copy");
    assert!(s.bytes().all(|b| b == 0), "every byte zeroed");
    wipe_text(&mut None);
}

#[test]
fn picture_keys() {
    let mut f = Field::new();
    assert_eq!(action_of(BodyKind::Picture, Key::Enter, &mut f, 0), Action::Submit);
    assert_eq!(action_of(BodyKind::Picture, Key::Escape, &mut f, 0), Action::Cancel);
    assert_eq!(action_of(BodyKind::Picture, Key::Text('q'), &mut f, 0), Action::Cancel);
    assert_eq!(action_of(BodyKind::Picture, Key::Text('a'), &mut f, 0), Action::None);
    assert!(f.secret().is_empty(), "no text reaches the buffer");
}

#[test]
fn a_driver_without_clicks_binds_no_pointer() {
    let mut d = Lender { message: String::new(), users: Vec::new(), confirm: true };
    assert!(!d.clicks(), "the polkit card's driver does not override it");
    assert_eq!(d.click(), Next::Stay);
}

#[test]
fn the_rows_of_a_draw_are_wiped() {
    use crate::card::{Span, Tone, wipe_rows};
    let mut rows = vec![vec![Span { text: "Password  hunter2".into(), tone: Tone::Text }]];
    let ptr = rows[0][0].text.as_ptr();
    wipe_rows(&mut rows);
    assert_eq!(rows[0][0].text.as_ptr(), ptr);
    assert!(rows[0][0].text.bytes().all(|b| b == 0));
}

#[test]
fn a_confirm_card_ignores_enter_until_it_has_had_the_keyboard_for_a_moment() {
    let t = Instant::now();
    let held = held_back;
    // Focus not yet taken, or just taken: the Enter of another window must not answer.
    assert!(held(BodyKind::Confirm, &Key::Enter, false, None, t));
    assert!(held(BodyKind::Confirm, &Key::Enter, false, Some(t), t));
    assert!(held(BodyKind::Confirm, &Key::Enter, false, Some(t), t + ARM_DELAY - Duration::from_millis(1)));
    // Past the delay a fresh press answers.
    assert!(!held(BodyKind::Confirm, &Key::Enter, false, Some(t), t + ARM_DELAY));
    // Escape (deny) and the other kinds are never held back.
    assert!(!held(BodyKind::Confirm, &Key::Escape, false, Some(t), t));
    assert!(!held(BodyKind::Field, &Key::Enter, false, Some(t), t));
    assert!(!held(BodyKind::Picture, &Key::Enter, false, Some(t), t));
}

#[test]
fn a_repeat_never_answers_a_confirm_card() {
    // A press begun inside the delay is dropped, and its auto-repeat must not answer after it.
    let t = Instant::now();
    assert!(held_back(BodyKind::Confirm, &Key::Enter, true, Some(t), t + ARM_DELAY * 10));
}

#[test]
fn the_card_passes_the_saved_theme() {
    use alpheus_common::temp_path::TempPath;
    let config = TempPath::dir("card-theme-config");
    let state = TempPath::dir("card-theme-state");
    let none = TempPath::dir("card-theme-none");
    std::fs::write(state.join("settings.toml"), "[theme]\nmode = \"light\"\n").unwrap();
    std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let saved = roles_in(&config, &state, None);
    std::fs::write(config.join("theme.toml"), "mode = \"light\"\n").unwrap();
    let light = roles_in(&config, &none, None);
    std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let dark = roles_in(&config, &none, None);
    assert_ne!(light, dark);
    assert_eq!(saved, light, "the saved mode wins over theme.toml's");
}
