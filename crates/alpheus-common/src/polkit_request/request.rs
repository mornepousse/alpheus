//! `Request`, what polkit asked for, the caps of its byte format and its encoding.

use super::identity::Identity;
use super::probe::HelperPaths;
use std::path::Path;

pub const MAX_COOKIE: usize = 256;
/// Bytes.
pub const MAX_MESSAGE: usize = 4096;
pub const MAX_IDENTITIES: usize = 64;
pub const MAX_PATH: usize = 4096;

pub(super) const MAGIC: &[u8] = b"AP1";
pub(super) const TAG_USER: u8 = 1;
pub(super) const TAG_GROUP: u8 = 2;

/// What polkit asked for. No `Debug`: the cookie and the message stay out of logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub cookie: String,
    pub message: String,
    pub identities: Vec<Identity>,
    pub helper: HelperPaths,
}

/// The request as bytes. The message is cut at `MAX_MESSAGE` on a char boundary and only the
/// first `MAX_IDENTITIES` identities are kept.
pub fn encode(r: &Request) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    put_str(&mut out, &r.cookie);
    let mut end = r.message.len().min(MAX_MESSAGE);
    while !r.message.is_char_boundary(end) {
        end -= 1;
    }
    put_str(&mut out, &r.message[..end]);
    put_path(&mut out, r.helper.socket.as_deref());
    put_path(&mut out, r.helper.setuid.as_deref());
    let ids = &r.identities[..r.identities.len().min(MAX_IDENTITIES)];
    out.extend_from_slice(&u32::try_from(ids.len()).unwrap_or(0).to_le_bytes());
    for id in ids {
        let (tag, n) = match *id {
            Identity::User(n) => (TAG_USER, n),
            Identity::Group(n) => (TAG_GROUP, n),
        };
        out.push(tag);
        out.extend_from_slice(&n.to_le_bytes());
    }
    out
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&u32::try_from(s.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn put_path(out: &mut Vec<u8>, p: Option<&Path>) {
    match p.and_then(Path::to_str) {
        Some(s) if s.len() <= MAX_PATH => {
            out.push(1);
            put_str(out, s);
        }
        _ => out.push(0),
    }
}
