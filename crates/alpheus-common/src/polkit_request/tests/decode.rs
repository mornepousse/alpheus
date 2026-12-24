//! Tests of the reader: truncation, caps, tags, the magic and trailing bytes.

use super::request::sample;
use crate::polkit_request::decode::*;
use crate::polkit_request::identity::Identity;
use crate::polkit_request::request::encode;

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
