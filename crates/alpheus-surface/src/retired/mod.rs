//! Wayland objects whose last reference must not be dropped inside calloop's dispatch.
//!
//! Never:
//! - drop a released keyboard where calloop is borrowing its sources: every release goes through
//!   `Keyboard::retire`, and the loop drains this list right after each `dispatch` returns
//!   (`a_released_keyboard_is_retired_then_dropped_after_the_dispatch`);
//! - hold one for ever: the list drops whatever no one else references.
//!
//! See: docs/decisions.md ("A released keyboard is retired, then dropped after the dispatch").

mod list;
mod shared;

pub use list::Retired;
pub use shared::Shared;

#[cfg(test)]
mod tests;
