//! `Retired`, the released objects still held elsewhere, dropped after the dispatch.

use crate::retired::shared::Shared;

/// The released objects still held elsewhere. Empty at rest: a `delete_id` follows every release
/// promptly, and a repeat timer's closure goes at its next firing once its key is up or its surface
/// dead, each waking the loop by itself (nothing is armed here). The exception: a keyboard lost
/// with a key repeating (module doc).
#[derive(Debug)]
pub struct Retired<T: Shared> {
    held: Vec<T>,
}

impl<T: Shared> Default for Retired<T> {
    fn default() -> Self {
        Retired { held: Vec::new() }
    }
}

impl<T: Shared> Retired<T> {
    /// Keeps `t` until `drain` finds it held by no one else.
    pub fn hold(&mut self, t: T) {
        self.held.push(t);
    }

    /// Called once after `dispatch` returns (never inside it): drops what no one else holds any
    /// more, which makes this drop the last one, outside calloop's borrow.
    pub fn drain(&mut self) {
        self.held.retain(Shared::shared);
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}
