//! Tests of the card's log line.

use super::super::log::*;

#[test]
fn log_uses_the_program_name() {
    set_program("alpheus-test-prompt");
    let mut out = Vec::new();
    log_to(&mut out, "no font");
    assert_eq!(String::from_utf8(out).unwrap(), "alpheus-test-prompt: no font\n");
}
