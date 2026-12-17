//! The password's buffer: a fixed, locked, wiped array, never a `String`.
//!
//! The buffer is as large as the helper reads (`CAPACITY`), so it never grows and never moves:
//! a `Box<Secret>` sits at one address, `mlock`ed best effort so it stays out of swap, and every
//! byte is overwritten with volatile writes after each use and on drop. A character is taken
//! whole or not at all, so the helper always receives valid UTF-8.
//!
//! Never:
//! - derive `Clone` or `Debug`: a copy or a dump would defeat the wipe;
//! - hold the password in a growable type: a `Vec` or `String` may reallocate and leave a copy;
//! - move a `Secret` out of its box: the move would leave an unwiped, unlocked copy behind;
//! - hold more `unsafe` than the volatile write and `mlock`/`munlock`, each with its `// SAFETY:`.
//!
//! See: docs/features/polkit.md.

use std::sync::atomic::{Ordering, compiler_fence};

/// What polkit's helper `fgets` reads: 510 bytes. The polkit prompt's `helper_protocol::MAX_RESPONSE`
/// is the same figure, and a test there asserts they agree.
pub const CAPACITY: usize = 510;

pub struct Secret {
    buf: [u8; CAPACITY],
    len: usize,
}

impl Secret {
    /// A boxed, empty, `mlock`ed secret (the lock is best effort: a refusal changes nothing).
    pub fn new() -> Box<Secret> {
        let s = Box::new(Secret { buf: [0; CAPACITY], len: 0 });
        // SAFETY: the pointer and length describe the box's own, live buffer.
        unsafe { libc::mlock(s.buf.as_ptr().cast(), CAPACITY) };
        s
    }

    /// Appends `c` whole; `false` and no change when it would pass `CAPACITY` bytes.
    pub fn push(&mut self, c: char) -> bool {
        let mut utf8 = [0u8; 4];
        let bytes = c.encode_utf8(&mut utf8).as_bytes();
        if self.len + bytes.len() > CAPACITY {
            wipe_bytes(&mut utf8);
            return false;
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        wipe_bytes(&mut utf8);
        true
    }

    /// Removes the last character; `false` when empty.
    pub fn pop(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        // Back over continuation bytes (10xxxxxx) to the character's first byte.
        let mut at = self.len - 1;
        while at > 0 && self.buf[at] & 0xC0 == 0x80 {
            at -= 1;
        }
        wipe_bytes(&mut self.buf[at..self.len]);
        self.len = at;
        true
    }

    pub fn bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    /// Characters held (not bytes).
    pub fn chars(&self) -> usize {
        self.bytes().iter().filter(|&&b| b & 0xC0 != 0x80).count()
    }

    /// The whole buffer, spare bytes included: a test reads it to prove a wipe zeroed it.
    #[cfg(test)]
    pub(crate) fn raw(&self) -> &[u8] {
        &self.buf
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn wipe(&mut self) {
        wipe_bytes(&mut self.buf);
        self.len = 0;
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.wipe();
        // SAFETY: the same live buffer `new` locked; munlock on an unlocked range is harmless.
        unsafe { libc::munlock(self.buf.as_ptr().cast(), CAPACITY) };
    }
}

/// Zeroes `b` with volatile writes the optimiser may not drop.
pub fn wipe_bytes(b: &mut [u8]) {
    for byte in b.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, exclusive reference to one initialised u8.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    //! Tests that the buffer itself is zeroed, which the public API cannot show.

    use super::*;

    #[test]
    fn wipe_zeroes_the_whole_array() {
        let mut s = Secret::new();
        for c in "hunté".chars() {
            s.push(c);
        }
        s.wipe();
        assert!(s.buf.iter().all(|&b| b == 0));
        assert!(s.is_empty());
    }

    #[test]
    fn pop_zeroes_the_popped_bytes() {
        let mut s = Secret::new();
        for c in "ab€".chars() {
            s.push(c);
        }
        let before = s.len;
        assert!(s.pop());
        assert_eq!(before, 5);
        assert!(s.buf[2..5].iter().all(|&b| b == 0));
        assert_eq!(s.bytes(), b"ab");
    }
}
