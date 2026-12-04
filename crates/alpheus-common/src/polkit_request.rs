//! The request the polkit agent hands its prompt, and the byte format that carries it.
//!
//! `alpheus-polkit` (resident) encodes a `Request` and writes it on the stdin of
//! `alpheus-polkit-prompt`, which decodes it. The format is `b"AP1"`, then length-prefixed
//! strings (u32 LE), the two helper paths (a tag, then a string) and the identities (a u32 LE
//! count, then a tag and a u32 LE id each). Every size is capped and checked as it is read.
//! `encode` does not cap the cookie: cutting it would break the authentication, so the resident
//! refuses a `BeginAuthentication` whose cookie is over `MAX_COOKIE` (Lot 3), and `decode` refuses
//! it too.
//! `probe_helper` finds polkit's authentication helper, by socket or setuid binary.
//!
//! Never:
//! - derive `Debug` on `Request`: it carries the cookie and the message, which no log may show;
//! - read an unbounded field: every length is checked against its cap before anything is taken;
//! - touch the disk itself: `probe_helper` asks the caller's `exists`, so tests use no real path.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::path::{Path, PathBuf};

pub const MAX_COOKIE: usize = 256;
/// Bytes.
pub const MAX_MESSAGE: usize = 4096;
pub const MAX_IDENTITIES: usize = 64;
pub const MAX_PATH: usize = 4096;
pub const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";
pub const SETUID_CANDIDATES: [&str; 4] = [
    "/run/wrappers/bin/polkit-agent-helper-1",
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];

const MAGIC: &[u8] = b"AP1";
const TAG_USER: u8 = 1;
const TAG_GROUP: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    User(u32),
    Group(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HelperPaths {
    pub socket: Option<PathBuf>,
    pub setuid: Option<PathBuf>,
}

/// What polkit asked for. No `Debug`: the cookie and the message stay out of logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub cookie: String,
    pub message: String,
    pub identities: Vec<Identity>,
    pub helper: HelperPaths,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    TooLong,
    BadUtf8,
    BadTag,
    Trailing,
    BadMagic,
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

/// Reads one request, refusing anything truncated, over a cap, wrongly tagged or followed by more bytes.
pub fn decode(bytes: &[u8]) -> Result<Request, DecodeError> {
    let mut cur = Cursor { bytes };
    if cur.take(MAGIC.len())? != MAGIC {
        return Err(DecodeError::BadMagic);
    }
    let cookie = cur.string(MAX_COOKIE)?;
    let message = cur.string(MAX_MESSAGE)?;
    let socket = cur.path()?;
    let setuid = cur.path()?;
    let count = cur.u32()? as usize;
    if count > MAX_IDENTITIES {
        return Err(DecodeError::TooLong);
    }
    let mut identities = Vec::with_capacity(count);
    for _ in 0..count {
        let tag = cur.take(1)?[0];
        let n = cur.u32()?;
        identities.push(match tag {
            TAG_USER => Identity::User(n),
            TAG_GROUP => Identity::Group(n),
            _ => return Err(DecodeError::BadTag),
        });
    }
    if !cur.bytes.is_empty() {
        return Err(DecodeError::Trailing);
    }
    Ok(Request { cookie, message, identities, helper: HelperPaths { socket, setuid } })
}

struct Cursor<'a> {
    bytes: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.bytes.len() < n {
            return Err(DecodeError::Truncated);
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(head)
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn string(&mut self, cap: usize) -> Result<String, DecodeError> {
        let len = self.u32()? as usize;
        if len > cap {
            return Err(DecodeError::TooLong);
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw).map(str::to_owned).map_err(|_| DecodeError::BadUtf8)
    }

    fn path(&mut self) -> Result<Option<PathBuf>, DecodeError> {
        match self.take(1)?[0] {
            0 => Ok(None),
            1 => Ok(Some(PathBuf::from(self.string(MAX_PATH)?))),
            _ => Err(DecodeError::BadTag),
        }
    }
}

/// Polkit's helper on this machine: the socket if present, and the first setuid candidate present.
pub fn probe_helper(exists: impl Fn(&Path) -> bool) -> HelperPaths {
    let socket = exists(Path::new(HELPER_SOCKET)).then(|| PathBuf::from(HELPER_SOCKET));
    let setuid = SETUID_CANDIDATES.iter().find(|p| exists(Path::new(p))).map(PathBuf::from);
    HelperPaths { socket, setuid }
}

#[cfg(test)]
mod tests;
