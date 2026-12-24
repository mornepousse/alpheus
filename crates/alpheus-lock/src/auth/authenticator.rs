//! `Authenticator`, what an authentication child runs, and `serve`, the child's loop around it.

use crate::auth::wire::{self, Verdict};
use crate::password::secret::new_secret;
use std::io::{Read, Write};

/// What the child runs: `fake::Fake` in tests, `pam::Pam` in the locker.
pub trait Authenticator {
    fn check(&mut self, password: &[u8]) -> Verdict;
}

/// The child's loop: one attempt in, read straight into a locked Secret (no other copy), checked,
/// the buffer wiped, one reply out. Returns at the parent's end (EOF) or on a malformed attempt:
/// the parent then reads EOF and says "unavailable".
pub fn serve<S: Read + Write, A: Authenticator>(stream: &mut S, auth: &mut A) {
    let mut secret = new_secret();
    loop {
        let mut h = [0u8; 2];
        if stream.read_exact(&mut h).is_err() {
            return;
        }
        if secret.read_from(stream, usize::from(u16::from_le_bytes(h))).is_err() {
            return;
        }
        let verdict = auth.check(secret.bytes());
        secret.wipe();
        if wire::reply(stream, &verdict).is_err() {
            return;
        }
    }
}
