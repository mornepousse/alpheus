//! The parent–child wire (spec § 3). One attempt, parent to child: a little-endian u16 length,
//! then the password's bytes. One reply, child to parent: a verdict byte, OK or FAIL; or
//! ACCOUNT_REFUSED followed by the system's message, a little-endian u16 length (at most
//! MESSAGE_BYTES) and that many UTF-8 bytes (Mae, 2026-10-09: the password was right but PAM's
//! account check refused). One attempt at a time (the field's in-flight guard).
//!
//! Anything else from a child is garbage and reads as FAIL, never OK; after it the `Decoder` is
//! poisoned (it yields nothing more) and the session drops that child as lost.

use crate::secret::CAPACITY;
use std::io::{self, Write};

pub const OK: u8 = 0x01;
pub const FAIL: u8 = 0x00;
pub const ACCOUNT_REFUSED: u8 = 0x02;
/// The system's message is cut to this many characters (Mae, 2026-10-09).
pub const MESSAGE_CHARS: usize = 120;
/// MESSAGE_CHARS characters of UTF-8 at most: the decoder refuses a longer length.
pub const MESSAGE_BYTES: usize = MESSAGE_CHARS * 4;
/// The longest reply: the verdict, the length, the message.
pub const REPLY_MAX: usize = 3 + MESSAGE_BYTES;

/// The child's answer to one attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Fail,
    /// The password was right, the account is refused (expired, pam_access, faillock…): stay
    /// locked; the system's own message, cleaned and capped, possibly empty.
    AccountRefused(String),
}

/// The length prefix; None past the buffer's capacity (CAPACITY fits a u16).
pub fn header(len: usize) -> Option<[u8; 2]> {
    if len > CAPACITY {
        return None;
    }
    u16::try_from(len).ok().map(u16::to_le_bytes)
}

/// Writes one attempt: the length, then the bytes, in two writes (the password is never copied
/// into a buffer of ours that is not wiped). The child reads them straight into its locked Secret.
pub fn send(w: &mut impl Write, password: &[u8]) -> io::Result<()> {
    let h = header(password.len()).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "a password longer than the buffer"))?;
    w.write_all(&h)?;
    w.write_all(password)?;
    w.flush()
}

/// `s` cut to its first MESSAGE_CHARS characters.
pub fn cap(s: &str) -> &str {
    s.char_indices().nth(MESSAGE_CHARS).and_then(|(i, _)| s.get(..i)).unwrap_or(s)
}

/// Writes one reply in a single write (the child's side); the message is capped first.
pub fn reply(w: &mut impl Write, verdict: &Verdict) -> io::Result<()> {
    let mut buf = [0u8; REPLY_MAX];
    let n = match verdict {
        Verdict::Ok => put(&mut buf, &[OK]),
        Verdict::Fail => put(&mut buf, &[FAIL]),
        Verdict::AccountRefused(m) => {
            let m = cap(m).as_bytes();
            let len = u16::try_from(m.len()).unwrap_or(0).to_le_bytes();
            put(&mut buf, &[ACCOUNT_REFUSED, len[0], len[1]]) + buf.get_mut(3..).map_or(0, |rest| put(rest, m))
        }
    };
    w.write_all(buf.get(..n).unwrap_or(&[FAIL]))?;
    w.flush()
}

/// Copies `src` to the start of `dst` if it fits; the bytes copied.
fn put(dst: &mut [u8], src: &[u8]) -> usize {
    match dst.get_mut(..src.len()) {
        Some(d) => {
            d.copy_from_slice(src);
            src.len()
        }
        None => 0,
    }
}

/// The parent's side: bytes in as they arrive (the socket may hand a reply over in pieces), a
/// verdict out once one is whole.
pub struct Decoder {
    buf: [u8; REPLY_MAX],
    filled: usize,
    poisoned: bool,
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder { buf: [0; REPLY_MAX], filled: 0, poisoned: false }
    }

    /// One byte from the child; a verdict when it completes one.
    pub fn push(&mut self, b: u8) -> Option<Verdict> {
        if self.poisoned {
            return None;
        }
        if self.filled == 0 {
            match b {
                OK => return Some(Verdict::Ok),
                FAIL => return Some(Verdict::Fail),
                ACCOUNT_REFUSED => {}
                _ => return self.poison(),
            }
        }
        match self.buf.get_mut(self.filled) {
            Some(slot) => *slot = b,
            None => return self.poison(),
        }
        self.filled += 1;
        if self.filled < 3 {
            return None;
        }
        let (Some(&lo), Some(&hi)) = (self.buf.get(1), self.buf.get(2)) else { return self.poison() };
        let len = usize::from(u16::from_le_bytes([lo, hi]));
        if len > MESSAGE_BYTES {
            return self.poison();
        }
        if self.filled < 3 + len {
            return None;
        }
        self.filled = 0;
        let text = self.buf.get(3..3 + len).map(std::str::from_utf8);
        match text {
            Some(Ok(t)) => Some(Verdict::AccountRefused(cap(&alpheus_daemon::text::clean(t)).to_string())),
            _ => self.poison(),
        }
    }

    /// Garbage: a FAIL, then nothing more from this child.
    fn poison(&mut self) -> Option<Verdict> {
        self.poisoned = true;
        self.filled = 0;
        Some(Verdict::Fail)
    }

    /// Garbage was seen: nothing more is read from this child.
    pub fn poisoned(&self) -> bool {
        self.poisoned
    }
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every verdict `bytes` completes, then whether the decoder ended poisoned.
    fn decode(bytes: &[u8]) -> (Vec<Verdict>, bool) {
        let mut d = Decoder::new();
        let got = bytes.iter().filter_map(|b| d.push(*b)).collect();
        (got, d.poisoned())
    }

    fn encoded(v: &Verdict) -> Vec<u8> {
        let mut out = Vec::new();
        reply(&mut out, v).unwrap();
        out
    }

    #[test]
    fn the_length_is_a_little_endian_u16_capped_at_the_buffer() {
        assert_eq!(header(0), Some([0, 0]));
        assert_eq!(header(15), Some([15, 0]));
        assert_eq!(header(CAPACITY), Some([0, 4]));
        assert_eq!(header(CAPACITY + 1), None);
    }

    #[test]
    fn an_attempt_is_its_length_then_its_bytes() {
        let mut out = Vec::new();
        send(&mut out, b"abc").unwrap();
        assert_eq!(out, [3, 0, b'a', b'b', b'c']);
        assert!(send(&mut Vec::new(), &[b'x'; CAPACITY + 1]).is_err());
    }

    #[test]
    fn only_the_ok_byte_is_ok() {
        assert_eq!(decode(&[OK]), (vec![Verdict::Ok], false));
        assert_eq!(decode(&[FAIL]), (vec![Verdict::Fail], false));
        for b in [3, 0x7f, 0xff] {
            assert_eq!(decode(&[b]), (vec![Verdict::Fail], true), "{b}");
        }
    }

    #[test]
    fn verdicts_round_trip_in_one_write_each() {
        for v in [
            Verdict::Ok,
            Verdict::Fail,
            Verdict::AccountRefused(String::new()),
            Verdict::AccountRefused("Password expired. Ask your administrator.".into()),
        ] {
            assert_eq!(decode(&encoded(&v)), (vec![v.clone()], false));
        }
        assert_eq!(encoded(&Verdict::Ok), [OK]);
        assert_eq!(encoded(&Verdict::AccountRefused("é".into())), [ACCOUNT_REFUSED, 2, 0, 0xc3, 0xa9]);
        let mut all = encoded(&Verdict::AccountRefused("x".into()));
        all.extend(encoded(&Verdict::Fail));
        all.extend(encoded(&Verdict::Ok));
        assert_eq!(decode(&all).0, [Verdict::AccountRefused("x".into()), Verdict::Fail, Verdict::Ok], "one after another");
    }

    #[test]
    fn the_message_is_capped_on_both_sides() {
        let long = "é".repeat(MESSAGE_CHARS + 30);
        let bytes = encoded(&Verdict::AccountRefused(long.clone()));
        assert_eq!(bytes.len(), 3 + 2 * MESSAGE_CHARS, "the child caps before sending");
        let wide = encoded(&Verdict::AccountRefused("🔒".repeat(MESSAGE_CHARS + 1)));
        assert_eq!(wide.len(), REPLY_MAX, "the longest reply fits");
        assert_eq!(decode(&wide).0, [Verdict::AccountRefused("🔒".repeat(MESSAGE_CHARS))]);
        assert_eq!(decode(&bytes).0, [Verdict::AccountRefused("é".repeat(MESSAGE_CHARS))]);
        assert_eq!(cap("abc"), "abc");
        assert_eq!(cap(&long).chars().count(), MESSAGE_CHARS);
    }

    #[test]
    fn garbage_is_a_failure_never_ok() {
        let too_long = (MESSAGE_BYTES as u16 + 1).to_le_bytes();
        let (got, poisoned) = decode(&[ACCOUNT_REFUSED, too_long[0], too_long[1], OK, OK]);
        assert_eq!((got, poisoned), (vec![Verdict::Fail], true), "a length past the cap: FAIL, and the OK bytes after it are never read");
        let (got, poisoned) = decode(&[ACCOUNT_REFUSED, 2, 0, 0xff, 0xfe, OK]);
        assert_eq!((got, poisoned), (vec![Verdict::Fail], true), "not UTF-8");
        let (got, _) = decode(&[ACCOUNT_REFUSED, 4, 0, b'a', 0x1b, b'[', b'b']);
        assert_eq!(got, [Verdict::AccountRefused("a[b".into())], "the parent cleans too");
        assert_eq!(decode(&[9, OK]), (vec![Verdict::Fail], true));
    }
}
