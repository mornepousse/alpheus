//! Tests of the password field and its buffer.

use super::*;
use crate::secret::wipe_bytes;

fn type_str(f: &mut Field, s: &str) {
    for c in s.chars() {
        f.key(Key::Text(c), 1);
    }
}

#[test]
fn typing_fills_and_backspace_removes() {
    let mut f = Field::new();
    assert_eq!(f.key(Key::Text('a'), 1), Action::Redraw);
    type_str(&mut f, "é");
    assert_eq!(f.secret(), "aé".as_bytes());
    assert_eq!(f.key(Key::Backspace, 1), Action::Redraw);
    assert_eq!(f.secret(), b"a");
    f.key(Key::Backspace, 1);
    assert_eq!(f.key(Key::Backspace, 1), Action::None);
    assert!(f.secret().is_empty());
}

#[test]
fn enter_submits_only_once_asked() {
    let mut f = Field::new();
    assert_eq!(f.key(Key::Enter, 1), Action::None);
    f.ask("Password: ".into(), Echo::Hidden);
    assert_eq!(f.key(Key::Enter, 1), Action::Submit);
}

#[test]
fn escape_cancels() {
    assert_eq!(Field::new().key(Key::Escape, 1), Action::Cancel);
}

#[test]
fn tab_moves_only_with_several_users() {
    let mut f = Field::new();
    assert_eq!(f.key(Key::Tab, 1), Action::None);
    assert_eq!(f.key(Key::Tab, 2), Action::NextUser);
}

#[test]
fn control_chars_are_ignored() {
    let mut f = Field::new();
    assert_eq!(f.key(Key::Text('\n'), 1), Action::None);
    assert_eq!(f.key(Key::Text('\u{1b}'), 1), Action::None);
    assert!(f.secret().is_empty());
}

#[test]
fn full_secret_refuses_whole_char() {
    let mut f = Field::new();
    type_str(&mut f, &"a".repeat(509));
    assert_eq!(f.key(Key::Text('é'), 1), Action::None);
    assert_eq!(f.secret().len(), 509);
    assert_eq!(f.key(Key::Text('a'), 1), Action::Redraw);
    assert_eq!(f.secret().len(), 510);
    assert_eq!(f.key(Key::Text('a'), 1), Action::None);
}

#[test]
fn hidden_shows_dots_visible_shows_text() {
    let mut f = Field::new();
    f.ask("Password: ".into(), Echo::Hidden);
    type_str(&mut f, "aé");
    assert!(matches!(f.view().shown, Shown::Dots(2)));
    assert_eq!(f.view().prompt, "Password: ");
    f.ask("Code: ".into(), Echo::Visible);
    assert!(matches!(f.view().shown, Shown::Text("aé")));
}

#[test]
fn submitted_wipes() {
    let mut f = Field::new();
    f.ask("Password: ".into(), Echo::Hidden);
    type_str(&mut f, "hunter2");
    f.submitted();
    assert!(f.secret().is_empty());
    assert_eq!(f.key(Key::Enter, 1), Action::None);
}

#[test]
fn reset_clears_prompt_and_secret() {
    let mut f = Field::new();
    f.ask("Password: ".into(), Echo::Hidden);
    type_str(&mut f, "x");
    f.reset();
    assert!(f.secret().is_empty());
    assert_eq!(f.view().prompt, "");
}

#[test]
fn notice_is_kept_until_cleared() {
    let mut f = Field::new();
    f.notice(Notice::Error("nope".into()));
    assert!(matches!(f.notice_ref(), Some(Notice::Error(t)) if t == "nope"));
    f.clear_notice();
    assert!(f.notice_ref().is_none());
}

#[test]
fn wipe_bytes_zeroes() {
    let mut b = *b"secret";
    wipe_bytes(&mut b);
    assert_eq!(b, [0; 6]);
}

#[test]
fn typing_after_a_visible_answer_is_hidden() {
    let mut f = Field::new();
    f.ask("Code: ".into(), Echo::Visible);
    type_str(&mut f, "123");
    f.submitted();
    type_str(&mut f, "pw");
    assert!(matches!(f.view().shown, Shown::Dots(2)));
}

#[test]
fn typing_after_a_reset_is_hidden() {
    let mut f = Field::new();
    f.ask("Code: ".into(), Echo::Visible);
    f.reset();
    type_str(&mut f, "pw");
    assert!(matches!(f.view().shown, Shown::Dots(2)));
}

#[test]
fn new_password_mismatch_resets() {
    let mut f = Field::new();
    f.ask_new("New: ".into(), "Repeat: ".into());
    assert!(f.stage() == Stage::NewFirst);
    type_str(&mut f, "ab");
    assert_eq!(f.key(Key::Enter, 1), Action::Redraw);
    assert!(f.stage() == Stage::NewRepeat);
    type_str(&mut f, "ac");
    assert_eq!(f.key(Key::Enter, 1), Action::Mismatch);
    assert!(f.stage() == Stage::NewFirst);
    assert!(f.secret().is_empty());
    // Both entries are gone: a second pass must be typed again from nothing.
    type_str(&mut f, "x");
    assert_eq!(f.key(Key::Enter, 1), Action::Redraw);
    type_str(&mut f, "x");
    assert_eq!(f.key(Key::Enter, 1), Action::Submit);
    assert_eq!(f.secret(), b"x");
}

#[test]
fn new_password_match_submits() {
    let mut f = Field::new();
    f.ask_new("New: ".into(), "Repeat: ".into());
    type_str(&mut f, "ab");
    f.key(Key::Enter, 1);
    type_str(&mut f, "ab");
    assert_eq!(f.key(Key::Enter, 1), Action::Submit);
    assert_eq!(f.secret(), b"ab");
}

#[test]
fn new_password_shows_each_stage_prompt() {
    let mut f = Field::new();
    f.ask_new("New: ".into(), "Repeat: ".into());
    assert_eq!(f.view().prompt, "New: ");
    type_str(&mut f, "ab");
    f.key(Key::Enter, 1);
    assert_eq!(f.view().prompt, "Repeat: ");
    assert!(matches!(f.view().shown, Shown::Dots(0)));
}

#[test]
fn escape_cancels_in_every_stage() {
    let mut f = Field::new();
    f.ask_new("New: ".into(), "Repeat: ".into());
    assert_eq!(f.key(Key::Escape, 1), Action::Cancel);
    type_str(&mut f, "ab");
    f.key(Key::Enter, 1);
    assert!(f.stage() == Stage::NewRepeat);
    assert_eq!(f.key(Key::Escape, 1), Action::Cancel);
}

#[test]
fn reset_forgets_both_entries() {
    let mut f = Field::new();
    f.ask_new("New: ".into(), "Repeat: ".into());
    type_str(&mut f, "ab");
    f.key(Key::Enter, 1);
    f.reset();
    assert!(f.stage() == Stage::Single);
    assert!(f.secret().is_empty());
}

#[test]
fn a_plain_ask_after_a_new_password_wipes_the_first_entry() {
    let mut f = Field::new();
    f.ask_new("New password: ".into(), "Repeat: ".into());
    type_str(&mut f, "abc");
    assert_eq!(f.key(Key::Enter, 1), Action::Redraw);
    assert!(f.first.as_ref().is_some_and(|s| s.bytes() == b"abc"), "parked while the repeat is typed");
    f.ask("Password: ".into(), Echo::Hidden);
    assert!(f.first.as_ref().is_none_or(|s| s.bytes().is_empty()), "nothing parked once a plain answer is asked");
}

#[test]
fn ctrl_u_clears_the_field() {
    let mut f = Field::new();
    type_str(&mut f, "hunter2");
    assert_eq!(f.key(Key::ClearLine, 1), Action::Redraw);
    assert!(f.secret().is_empty());
    assert!(matches!(f.view().shown, Shown::Dots(0)));
}

#[test]
fn ctrl_u_wipes_the_secret_bytes() {
    let mut f = Field::new();
    type_str(&mut f, "hunter2");
    let at = f.secret.bytes().as_ptr();
    f.key(Key::ClearLine, 1);
    // SAFETY: `at` is the start of the field's own page-sized buffer, alive as long as `f`; its 7
    // typed bytes were in bounds.
    let left = unsafe { std::slice::from_raw_parts(at, 7) };
    assert!(left.iter().all(|&b| b == 0), "the buffer is zeroed, not only shortened");
}

#[test]
fn ctrl_u_on_an_empty_field_changes_nothing() {
    let mut f = Field::new();
    assert_eq!(f.key(Key::ClearLine, 1), Action::None);
}

#[test]
fn escape_still_cancels() {
    let mut f = Field::new();
    type_str(&mut f, "x");
    assert_eq!(f.key(Key::Escape, 1), Action::Cancel);
}
