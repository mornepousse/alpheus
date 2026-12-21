//! Wayland objects whose last reference must not be dropped inside calloop's dispatch.
//!
//! Never:
//! - drop a released keyboard where calloop is borrowing its sources: every release goes through
//!   `Keyboard::retire`, and the loop drains this list right after each `dispatch` returns
//!   (`a_released_keyboard_is_retired_then_dropped_after_the_dispatch`);
//! - hold one for ever: the list drops whatever no one else references.
//!
//! See: docs/decisions.md ("A released keyboard is retired, then dropped after the dispatch").

use smithay_client_toolkit::reexports::client::Proxy;
use smithay_client_toolkit::reexports::client::protocol::wl_keyboard;
use std::sync::Arc;

/// Whether someone besides this handle still holds the object.
pub trait Shared {
    fn shared(&self) -> bool;
}

/// Its user data's other holders: wayland-backend's object map (until `delete_id`), the repeat
/// timer's closure, a queued event.
impl Shared for wl_keyboard::WlKeyboard {
    fn shared(&self) -> bool {
        self.object_data().is_some_and(|d| Arc::strong_count(d) > 1)
    }
}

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

#[cfg(test)]
mod tests;
