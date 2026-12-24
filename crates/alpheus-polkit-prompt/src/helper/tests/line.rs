//! Tests of the helper's line protocol.

use super::*;

#[test]
fn each_kind_is_parsed() {
    assert!(parse_line(b"PAM_PROMPT_ECHO_OFF Password: ") == HelperLine::EchoOff("Password: ".into()));
    assert!(parse_line(b"PAM_PROMPT_ECHO_ON Code: ") == HelperLine::EchoOn("Code: ".into()));
    assert!(parse_line(b"PAM_ERROR_MSG bad") == HelperLine::Error("bad".into()));
    assert!(parse_line(b"PAM_TEXT_INFO hi there") == HelperLine::Info("hi there".into()));
    assert!(parse_line(b"SUCCESS") == HelperLine::Success);
    assert!(parse_line(b"FAILURE") == HelperLine::Failure);
}

#[test]
fn the_text_is_unescaped() {
    let line = b"PAM_TEXT_INFO a\\nb \\\"q\\\" \\303\\251";
    assert!(parse_line(line) == HelperLine::Info("a\nb \"q\" é".into()));
}

#[test]
fn an_unknown_line_is_a_failure() {
    assert!(parse_line(b"WHATEVER x") == HelperLine::Failure);
    assert!(parse_line(b"") == HelperLine::Failure);
}

#[test]
fn lines_split_across_reads_are_joined() {
    let mut b = LineBuffer::new();
    assert!(b.push(b"PAM_PROMPT_ECHO_").is_empty());
    let got = b.push(b"OFF Password: \nSUCC");
    assert!(got == vec![HelperLine::EchoOff("Password: ".into())]);
    assert!(b.push(b"ESS\n") == vec![HelperLine::Success]);
}

#[test]
fn an_endless_line_poisons_the_buffer() {
    let mut b = LineBuffer::new();
    assert!(b.push(&vec![b'a'; MAX_LINE + 1]) == vec![HelperLine::Failure]);
    assert!(b.push(b"SUCCESS\n").is_empty());
}

#[test]
fn a_response_ends_with_one_newline() {
    let mut out = Vec::new();
    write_response(&mut out, b"pw").unwrap();
    assert_eq!(out, b"pw\n");
}

#[test]
fn a_response_over_510_bytes_is_refused() {
    let mut out = Vec::new();
    assert!(write_response(&mut out, &[b'a'; 511]).is_err());
    assert!(write_response(&mut out, &[b'a'; 510]).is_ok());
}

#[test]
fn a_response_with_a_newline_is_refused() {
    let mut out = Vec::new();
    let e = write_response(&mut out, b"a\nb").unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
    assert!(out.is_empty());
}

#[test]
fn success_with_trailing_text_is_a_failure() {
    assert!(parse_line(b"SUCCESS now") == HelperLine::Failure);
    assert!(parse_line(b"SUCCESS ") == HelperLine::Failure);
    assert!(parse_line(b"FAILURE x") == HelperLine::Failure);
}

#[test]
fn a_text_kind_needs_its_trailing_space() {
    assert!(parse_line(b"PAM_PROMPT_ECHO_OFF") == HelperLine::Failure);
    assert!(parse_line(b"PAM_TEXT_INFO") == HelperLine::Failure);
    assert!(parse_line(b"PAM_ERROR_MSG ") == HelperLine::Error(String::new()));
}

#[test]
fn capacity_matches_the_helper() {
    assert_eq!(MAX_RESPONSE, alpheus_card::secret::CAPACITY);
}
