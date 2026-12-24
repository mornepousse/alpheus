//! The notifications' pure half: the centre, a notification's text, the bubbles' layout and what a click does.

pub mod activation;
pub mod bubbles;
pub mod center;
pub mod close_reason;
pub mod effect;
pub mod entry;
pub mod notice_tabs;
pub mod shown;
mod text;
pub mod timeouts;

// What the daemon names from outside the notifications' own glue (the root's routes, the timer, the OSD's surface).
pub use bubbles::{holds as bubble_holds, moves as bubble_moves, start_scale as bubble_start_scale};
pub use close_reason::CloseReason;

#[cfg(test)]
mod tests;
