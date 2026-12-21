//! A password's only home: N bytes on a page of their own, locked in RAM, wiped with volatile
//! writes after each use and on drop. It cannot be printed or copied; `bytes()` reads it.
//!
//! Never: a copy, a printout or a comparison of the bytes, a password in a growable type, or more
//! `unsafe` than the volatile write and `mlock`/`munlock`, each with its `// SAFETY:`.
//! See: docs/decisions.md ("One password buffer"), docs/features/polkit.md

mod page;

use page::Page;
use std::io::{self, Read};
use std::sync::atomic::{Ordering, compiler_fence};

/// N bytes a password may take, typed or read whole, a character whole or not at all.
pub struct Secret<const N: usize> {
    buf: Box<Page<N>>,
    len: usize,
    locked: bool,
}

impl<const N: usize> Secret<N> {
    /// A fresh, empty buffer, locked in RAM when the kernel allows it. A refusal (RLIMIT_MEMLOCK)
    /// never stops anything: the buffer works unlocked, and `is_locked` says so.
    pub fn new() -> Self {
        const { assert!(N <= page::SIZE, "a Secret takes one page at most") };
        let buf = Box::new(Page([0u8; N]));
        // SAFETY: mlock(2) over the N bytes `buf` owns, allocated until `Drop` unlocks them.
        let locked = unsafe { libc::mlock(buf.0.as_ptr().cast(), N) } == 0;
        Secret { buf, len: 0, locked }
    }

    /// Whether the kernel accepted the `mlock`; the caller logs a refusal once, in its own word.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// The typed bytes, never the unused part of the buffer.
    pub fn bytes(&self) -> &[u8] {
        self.buf.0.get(..self.len).unwrap_or(&[])
    }

    /// The whole buffer, spare bytes included: a test reads it to prove a wipe zeroed it.
    #[cfg(any(test, feature = "testing"))]
    pub fn raw(&self) -> &[u8] {
        &self.buf.0
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Characters typed (UTF-8 code points, counted by their lead bytes): the field's dots.
    pub fn chars(&self) -> usize {
        self.bytes().iter().filter(|b| **b & 0xC0 != 0x80).count()
    }

    /// Appends `c` whole; false, and nothing written, when it would not fit.
    pub fn push(&mut self, c: char) -> bool {
        // A character takes 1 to 4 bytes; the copy on the stack is wiped before returning.
        let mut tmp = [0u8; 4];
        let n = c.encode_utf8(&mut tmp).len();
        let end = self.len + n;
        let fits = match (self.buf.0.get_mut(self.len..end), tmp.get(..n)) {
            (Some(dst), Some(src)) => {
                dst.copy_from_slice(src);
                self.len = end;
                true
            }
            _ => false,
        };
        wipe_bytes(&mut tmp);
        fits
    }

    /// Removes the last character (all its bytes) and wipes them; false when empty.
    pub fn pop(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        // Step back over continuation bytes (`10xxxxxx`) to the first byte of the last character.
        let mut start = self.len - 1;
        while start > 0 && self.buf.0.get(start).is_some_and(|b| b & 0xC0 == 0x80) {
            start -= 1;
        }
        if let Some(tail) = self.buf.0.get_mut(start..self.len) {
            wipe_bytes(tail);
        }
        self.len = start;
        true
    }

    /// Zeroes the whole buffer, not only the typed part.
    pub fn wipe(&mut self) {
        wipe_bytes(&mut self.buf.0[..]);
        self.len = 0;
    }

    /// Reads exactly `len` bytes from `r` (the child's side of the lock's wire). Longer than the
    /// buffer is refused before reading; a short read leaves the buffer wiped.
    pub fn read_from(&mut self, r: &mut impl Read, len: usize) -> io::Result<()> {
        self.wipe();
        let Some(dst) = self.buf.0.get_mut(..len) else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a password longer than the buffer"));
        };
        if let Err(e) = r.read_exact(dst) {
            self.wipe();
            return Err(e);
        }
        self.len = len;
        Ok(())
    }

    /// Drop's body, apart so a test can see its effect: every byte zeroed, then the page unlocked.
    fn scrub(&mut self) {
        self.wipe();
        if self.locked {
            // SAFETY: the range `new` locked, still owned by `buf` (freed after this).
            unsafe { libc::munlock(self.buf.0.as_ptr().cast(), N) };
            self.locked = false;
        }
    }
}

impl<const N: usize> Default for Secret<N> {
    fn default() -> Self {
        Secret::new()
    }
}

impl<const N: usize> Drop for Secret<N> {
    fn drop(&mut self) {
        self.scrub();
    }
}

/// Zeroes `bytes` with volatile writes, which the compiler cannot remove as dead stores; the fence
/// keeps later code (a free, a reuse) from being moved before them.
pub fn wipe_bytes(bytes: &mut [u8]) {
    for b in bytes.iter_mut() {
        // SAFETY: `b` is a valid, aligned, exclusive reference to one byte.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests;
