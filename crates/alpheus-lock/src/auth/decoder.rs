//! `Decoder`, the parent's reader of a child's replies.

use crate::auth::wire::{ACCOUNT_REFUSED, FAIL, MESSAGE_BYTES, OK, REPLY_MAX, Verdict, cap};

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
            Some(Ok(t)) => Some(Verdict::AccountRefused(cap(&alpheus_common::text::clean(t)).to_string())),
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
