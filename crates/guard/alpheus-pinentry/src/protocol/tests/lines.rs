//! Tests of the line reader: lines split, a long one skipped, the buffer bounded.

use crate::protocol::assuan::MAX_LINE;
use crate::protocol::got::Got;
use crate::protocol::lines::{Lines, READ};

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
