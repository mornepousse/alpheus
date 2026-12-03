//! Tests of the request format: round trip, caps, truncation, helper probing.

use super::*;

fn sample() -> Request {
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

#[test]
fn every_truncated_prefix_is_an_error() {
    let full = encode(&sample());
    for n in 0..full.len() {
        assert!(decode(&full[..n]).is_err(), "prefix of {n} bytes decoded");
    }
}

#[test]
fn trailing_bytes_are_refused() {
    let mut full = encode(&sample());
    full.push(0);
    assert_eq!(decode(&full).err(), Some(DecodeError::Trailing));
}

#[test]
fn oversized_cookie_is_refused() {
    let mut bytes = b"AP1".to_vec();
    bytes.extend_from_slice(&257u32.to_le_bytes());
    bytes.extend(std::iter::repeat_n(b'a', 257));
    assert_eq!(decode(&bytes).err(), Some(DecodeError::TooLong));
}

#[test]
fn unknown_identity_tag_is_refused() {
    let mut r = sample();
    r.identities = vec![Identity::User(1)];
    let mut bytes = encode(&r);
    // The identity is the last five bytes: tag, then the id.
    let at = bytes.len() - 5;
    bytes[at] = 9;
    assert_eq!(decode(&bytes).err(), Some(DecodeError::BadTag));
}

#[test]
fn bad_magic_is_refused() {
    let mut bytes = encode(&sample());
    bytes[0] = b'X';
    assert_eq!(decode(&bytes).err(), Some(DecodeError::BadMagic));
}

#[test]
fn invalid_utf8_is_refused() {
    let mut bytes = b"AP1".to_vec();
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.push(0xff);
    assert_eq!(decode(&bytes).err(), Some(DecodeError::BadUtf8));
}

#[test]
fn probe_prefers_the_socket_and_the_first_setuid_candidate() {
    let found = probe_help(&[HELPER_SOCKET, SETUID_CANDIDATES[1], SETUID_CANDIDATES[2]]);
    assert_eq!(found.socket, Some(PathBuf::from(HELPER_SOCKET)));
    assert_eq!(found.setuid, Some(PathBuf::from(SETUID_CANDIDATES[1])));
}

#[test]
fn probe_with_nothing_is_empty() {
    assert_eq!(probe_help(&[]), HelperPaths::default());
}

fn probe_help(present: &[&str]) -> HelperPaths {
    probe_helper(|p| present.iter().any(|s| Path::new(s) == p))
}

#[test]
fn too_many_identities_is_refused() {
    let mut bytes = b"AP1".to_vec();
    for s in ["c", "m"] {
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(s.as_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&65u32.to_le_bytes());
    assert_eq!(decode(&bytes).err(), Some(DecodeError::TooLong));
}
