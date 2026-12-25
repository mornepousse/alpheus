//! What to do with a clipboard offer: the MIME verdict, the password quiet window, the read buffer.
//!
//! See docs/features/clipboard.md. The read buffer is bounded. Pure: no log, no panic, no text in `Debug`.

pub mod mime;
pub mod password_quiet;
pub mod skip;
pub mod step;
#[cfg(test)]
mod tests;
pub mod verdict;

use crate::clipboard::history::MAX_BYTES;
use alpheus_common::launcher_ipc::scrub::zero;
use std::fmt;
use std::time::Duration;

/// A read that has not ended by then is skipped.
pub const READ_DEADLINE: Duration = Duration::from_secs(1);

/// What a read has so far: at most `MAX_BYTES + 1` bytes (one past the cap tells "too much").
#[derive(Default)]
pub struct ReadBuffer {
    bytes: Vec<u8>,
    over: bool,
}

impl fmt::Debug for ReadBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadBuffer").field("over", &self.over).finish()
    }
}

impl Drop for ReadBuffer {
    fn drop(&mut self) {
        zero(&mut self.bytes);
    }
}

impl ReadBuffer {
    pub fn push(&mut self, chunk: &[u8]) {
        // Room for the cap and the byte past it at once: the buffer never reallocates, so no
        // freed, unwiped fragment is left behind.
        self.bytes.reserve_exact((MAX_BYTES + 1).saturating_sub(self.bytes.capacity()));
        let room = (MAX_BYTES + 1).saturating_sub(self.bytes.len());
        let take = chunk.len().min(room);
        self.bytes.extend_from_slice(chunk.get(..take).unwrap_or_default());
        self.over = self.bytes.len() > MAX_BYTES;
    }

    pub fn over(&self) -> bool {
        self.over
    }

    /// The text, or `None` when over the cap or not UTF-8 (the bytes zeroed either way).
    pub fn finish(mut self) -> Option<String> {
        let mut bytes = std::mem::take(&mut self.bytes);
        if self.over {
            zero(&mut bytes);
            return None;
        }
        match String::from_utf8(bytes) {
            Ok(s) => Some(s),
            Err(e) => {
                let mut bytes = e.into_bytes();
                zero(&mut bytes);
                None
            }
        }
    }
}
