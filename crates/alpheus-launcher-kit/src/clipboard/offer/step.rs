//! `Step`, what one read of an offer's pipe gave.

use super::ReadBuffer;
use std::io::{self, ErrorKind};

/// What one read wake-up tells the loop to do next.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Continue,
    /// The end of the data, or the cap.
    Stop,
    Failed(ErrorKind),
}

/// The pure part of one read wake-up: `chunk` is the buffer the read filled.
pub fn step(read: io::Result<usize>, chunk: &[u8], buffer: &mut ReadBuffer) -> Step {
    match read {
        Ok(n) if n > 0 => {
            buffer.push(chunk.get(..n).unwrap_or_default());
            if buffer.over() { Step::Stop } else { Step::Continue }
        }
        Ok(_) => Step::Stop,
        Err(e) if e.kind() == ErrorKind::WouldBlock => Step::Continue,
        Err(e) => Step::Failed(e.kind()),
    }
}
