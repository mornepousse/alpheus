//! `Reading`, the one pending read of an offer, and the steps the loop takes on its pipe.
//!
//! Never: log, or show what was read.

use alpheus_launcher_kit::clipboard::offer::ReadBuffer;
use alpheus_launcher_kit::clipboard::offer::step::{Step, step};
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use std::io::{ErrorKind, Read};
use std::time::Instant;

/// The pending read: its loop source, what it has so far and when it started (the deadline).
pub(crate) struct Reading {
    pub(crate) token: RegistrationToken,
    pub(crate) buffer: ReadBuffer,
    pub(crate) started: Instant,
    /// Which read this is: a source of an older one that still wakes is ignored.
    pub(crate) generation: u64,
}

/// Whether a wake-up from the source of `generation` belongs to the pending read.
pub(crate) fn is_current(pending: Option<u64>, generation: u64) -> bool {
    pending == Some(generation)
}

/// One 4 KiB read per wake-up (the pipe is level-triggered): the step the loop takes next.
pub(crate) fn read_once(file: &mut impl Read, buffer: &mut ReadBuffer) -> Step {
    let mut chunk = [0u8; 4096];
    let read = loop {
        match file.read(&mut chunk) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            other => break other,
        }
    };
    let step = step(read, &chunk, buffer);
    chunk.fill(0);
    std::hint::black_box(&mut chunk);
    step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_source_is_not_current() {
        assert!(is_current(Some(3), 3));
        assert!(!is_current(Some(3), 2));
        assert!(!is_current(None, 3));
    }
}
