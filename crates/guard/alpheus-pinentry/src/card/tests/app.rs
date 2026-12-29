//! Tests of the program's life without a compositor: a session whose card cannot be shown.

use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use alpheus_card::screen::unavailable::Unavailable;

use crate::card::pinentry::app::serve;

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
