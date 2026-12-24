//! Tests of the helper's line protocol.

use crate::helper::line::{HelperLine, parse_line};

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
