//! `DecodeError` and the reader of the byte format: every size is capped and checked as it is read.

use super::identity::Identity;
use super::probe::HelperPaths;
use super::request::{MAGIC, MAX_COOKIE, MAX_IDENTITIES, MAX_MESSAGE, MAX_PATH, Request, TAG_GROUP, TAG_USER};
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    TooLong,
    BadUtf8,
    BadTag,
    Trailing,
    BadMagic,
}

struct Cursor<'a> {
    bytes: &'a [u8],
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
