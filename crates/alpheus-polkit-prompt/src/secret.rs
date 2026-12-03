//! The password's buffer (stub, completed by the field's commit): only `wipe_bytes` for now.
//!
//! Never:
//! - leave a copy of a password unwiped.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::sync::atomic::{Ordering, compiler_fence};

/// Zeroes `b` with volatile writes the optimiser may not drop.
pub fn wipe_bytes(b: &mut [u8]) {
    for byte in b.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, exclusive reference to one initialised u8.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}
