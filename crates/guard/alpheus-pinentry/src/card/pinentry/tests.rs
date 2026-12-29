//! Tests of the program's pure parts and of its life without a compositor: the line reader, the
//! data line, the labels, and a session whose card cannot be shown.

use super::*;

#[test]
fn data_line_is_escaped_in_a_secret() {
    let line = data_line("1é%\n\r".as_bytes()).unwrap();
    assert_eq!(line.bytes(), "D 1é%25%0A%0D\n".as_bytes());
}

#[test]
fn data_line_refuses_what_does_not_fit() {
    assert!(data_line(&[b'%'; 200]).is_none());
}

#[test]
fn a_card_closed_after_its_answer_is_hidden() {
    // The compositor closing the card comes as Cancel; with nothing asked the card must still go,
    // with its turn, or a retry would draw on a surface the compositor has dropped.
    let mut pinentry = Pinentry::new();
    pinentry.may_show = true;
    let mut field = Field::new();
    assert_eq!(pinentry.action(Action::Cancel, &mut field), Next::Hide);
    assert!(!pinentry.may_show, "the turn went with the card");
    // Other keys between cards still do nothing.
    assert_eq!(pinentry.action(Action::Redraw, &mut field), Next::Stay);
}
