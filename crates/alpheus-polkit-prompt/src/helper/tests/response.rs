//! Tests of the answer written to the helper: one line, bounded.

use std::io;

use crate::helper::response::{MAX_RESPONSE, write_response};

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
fn capacity_matches_the_helper() {
    assert_eq!(MAX_RESPONSE, alpheus_card::secret::CAPACITY);
}
