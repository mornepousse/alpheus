//! Tests of the program's pure parts and of its life without a compositor: the line reader, the
//! data line, the labels, and a session whose card cannot be shown.

use std::io::{Read, Write};
use std::time::{Duration, Instant};

use super::*;

fn got_line(g: Option<Got>) -> String {
    match g {
        Some(Got::Line(l)) => l,
        Some(Got::TooLong) => panic!("too long"),
        None => panic!("no line"),
    }
}

#[test]
fn lines_split_at_newlines_and_drop_cr() {
    let mut lines = Lines::default();
    let mut input: &[u8] = b"SETDESC a\r\nGET";
    assert_eq!(lines.fill(&mut input).unwrap(), 14);
    assert_eq!(got_line(lines.next_line()), "SETDESC a");
    assert!(lines.next_line().is_none(), "half a line waits for its end");
    let mut rest: &[u8] = b"PIN\n";
    lines.fill(&mut rest).unwrap();
    assert_eq!(got_line(lines.next_line()), "GETPIN");
    assert!(lines.next_line().is_none());
}

#[test]
fn a_line_past_the_limit_is_skipped_to_its_end() {
    let mut lines = Lines::default();
    let mut long = vec![b'a'; 3 * MAX_LINE];
    long.extend_from_slice(b"\nNOP\n");
    let mut input = long.as_slice();
    let mut got = Vec::new();
    while lines.fill(&mut input).unwrap() > 0 {
        while let Some(g) = lines.next_line() {
            got.push(g);
        }
        assert!(lines.held() <= MAX_LINE + READ, "the reader's buffer stays bounded");
    }
    assert!(matches!(got.as_slice(), [Got::TooLong, Got::Line(l)] if l == "NOP"));
}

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
fn labels_drop_mnemonics() {
    assert_eq!(plain("_OK"), "OK");
    assert_eq!(plain("Save__as _now"), "Save_as now");
    assert_eq!(plain("plain"), "plain");
}

#[test]
fn keys_name_the_buttons() {
    let mut texts = Texts::default();
    assert_eq!(keys(&texts, CardAsk::Pin), "⏎ OK  Esc Cancel");
    assert_eq!(keys(&texts, CardAsk::Confirm { one_button: true }), "⏎ OK");
    texts.ok = Some("_Unlock".into());
    texts.cancel = Some("_Not now".into());
    assert_eq!(keys(&texts, CardAsk::Confirm { one_button: false }), "⏎ Unlock  Esc Not now");
}

#[test]
fn prompts_get_a_space_and_a_default() {
    assert_eq!(prompt_of(""), "PIN: ");
    assert_eq!(prompt_of("Passphrase:"), "Passphrase: ");
    assert_eq!(prompt_of("PIN "), "PIN ");
    let mut texts = Texts::default();
    assert_eq!(title_of(&texts), DEFAULT_TITLE);
    texts.title = "Card".into();
    assert_eq!(title_of(&texts), "Card");
}

/// Serves `input` through `serve` with no compositor to reach; returns what was written, how long
/// it took and the exit code.
fn serve_without_display(input: &[u8]) -> (String, Duration, i32) {
    let (agent_in, mut to_pinentry) = io::pipe().unwrap();
    let (mut from_pinentry, agent_out) = io::pipe().unwrap();
    to_pinentry.write_all(input).unwrap();
    drop(to_pinentry);
    let start = Instant::now();
    let code = serve(agent_in.into(), agent_out.into(), |_| Err(Unavailable::NoDisplay));
    let took = start.elapsed();
    let mut out = String::new();
    from_pinentry.read_to_string(&mut out).unwrap();
    (out, took, code)
}

#[test]
fn no_display_cancels_at_once() {
    let (out, took, code) = serve_without_display(b"OPTION ttyname=/dev/pts/1\nGETPIN\nGETINFO flavor\nBYE\nNOP\n");
    assert_eq!(out, "OK Pleased to meet you\nOK\nERR 83886179 Operation cancelled\nD alpheus\nOK\nOK\n");
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!(code, 0);
}

#[test]
fn end_of_input_ends_the_run() {
    let (out, _, code) = serve_without_display(b"SETDESC x\n");
    assert_eq!(out, "OK Pleased to meet you\nOK\n");
    assert_eq!(code, 0);
}

#[test]
fn a_bye_is_seen_before_it_is_served() {
    let mut lines = Lines::default();
    let mut input: &[u8] = b"bye\r\n";
    lines.fill(&mut input).unwrap();
    assert!(lines.bye_next());
    let mut lines = Lines::default();
    let mut input: &[u8] = b"BYE";
    lines.fill(&mut input).unwrap();
    assert!(!lines.bye_next(), "not a whole line yet");
    let mut lines = Lines::default();
    let mut input: &[u8] = b"BYEBYE\nBYE\n";
    lines.fill(&mut input).unwrap();
    assert!(!lines.bye_next());
}

#[test]
fn held_lines_stay_bounded_while_nothing_is_served() {
    // A card is asked: nothing is served, yet a peer that keeps writing cannot grow the buffer.
    let mut lines = Lines::default();
    let flood = b"NOP\n".repeat(10 * MAX_LINE);
    let mut input = flood.as_slice();
    while lines.fill(&mut input).unwrap() > 0 {
        assert!(lines.held() <= MAX_LINE + READ, "{} bytes held", lines.held());
    }
    // What was kept is served in order once the card is answered.
    assert_eq!(got_line(lines.next_line()), "NOP");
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
