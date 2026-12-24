//! Tests of the request's encoding: the round trip and the message's cap.

use crate::polkit_request::decode::decode;
use crate::polkit_request::identity::Identity;
use crate::polkit_request::probe::{HELPER_SOCKET, HelperPaths, SETUID_CANDIDATES};
use crate::polkit_request::request::*;
use std::path::PathBuf;

pub(super) fn sample() -> Request {
    Request {
        cookie: "cookie-1".into(),
        message: "Authentication is needed é\nline two".into(),
        identities: vec![Identity::User(1000), Identity::User(0), Identity::Group(10)],
        helper: HelperPaths { socket: Some(PathBuf::from(HELPER_SOCKET)), setuid: Some(PathBuf::from(SETUID_CANDIDATES[1])) },
    }
}

#[test]
fn round_trip_keeps_every_field() {
    let r = sample();
    let back = decode(&encode(&r)).expect("decodes");
    assert_eq!(back.cookie, r.cookie);
    assert_eq!(back.message, r.message);
    assert_eq!(back.identities, r.identities);
    assert_eq!(back.helper, r.helper);
}

#[test]
fn encode_cuts_a_long_message_on_a_char_boundary() {
    let mut r = sample();
    r.message = "é".repeat(3000);
    let back = decode(&encode(&r)).expect("decodes");
    assert!(back.message.len() <= MAX_MESSAGE);
    assert!(back.message.chars().all(|c| c == 'é'));
    assert!(!back.message.is_empty());
}
