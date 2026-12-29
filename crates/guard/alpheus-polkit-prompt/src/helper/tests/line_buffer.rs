//! Tests of the line buffer: lines joined across reads, an endless one refused.

use crate::helper::line::HelperLine;
use crate::helper::line_buffer::{LineBuffer, MAX_LINE};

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
