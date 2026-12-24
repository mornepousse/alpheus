//! The bounded readers of the protocol's fields: a number, a text, a cut-short peer word, a sized body.

use super::super::error::IpcError;

pub(super) fn number(s: &str, what: &str) -> Result<usize, IpcError> {
    if s.is_empty() || s.len() > 12 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(IpcError::Malformed(format!("{what} is not a number: {:?}", cut(s))));
    }
    s.parse().map_err(|_| IpcError::Malformed(format!("{what} is not a number: {:?}", cut(s))))
}

pub(super) fn text(bytes: Vec<u8>, what: &str) -> Result<String, IpcError> {
    String::from_utf8(bytes).map_err(|_| IpcError::Malformed(format!("{what} is not UTF-8")))
}

/// At most 64 characters of peer-supplied text in an error message.
pub(super) fn cut(s: &str) -> String {
    s.chars().take(64).collect()
}

/// A reply's `<len>` bytes of text: `len` is a number up to `max` (`what` names it when too
/// large or not UTF-8), and `rest` is exactly that long.
pub(super) fn sized_body(rest: &[u8], len: &str, kind: &str, what: &'static str, max: usize) -> Result<String, IpcError> {
    let n = number(len, &format!("{kind} length"))?;
    if n > max {
        return Err(IpcError::TooLarge(what));
    }
    match rest.len().cmp(&n) {
        std::cmp::Ordering::Less => Err(IpcError::Truncated),
        std::cmp::Ordering::Greater => Err(IpcError::Malformed("bytes after the reply".into())),
        std::cmp::Ordering::Equal => text(rest.to_vec(), what),
    }
}
