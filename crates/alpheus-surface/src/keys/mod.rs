//! The keys a keyboard surface understands: a keysym with the layout applied, and its text.
//!
//! Never:
//! - read a scancode or a raw keycode: the layout the user chose decides what a key means (the
//!   power menu's row digits alone are read by position, in `power::position_digit`);
//! - decide what a key does: each box's own model does (`launcher::state`, `features::notes::keys`,
//!   the popups);
//! - repeat a key that must act once: the caller tells a repeat from a press
//!   (`the_keyboards_own_repeat_is_told_from_a_press`).
//!
//! See: docs/features/launcher.md, docs/features/notes.md and docs/features/quick-settings.md.

mod composing;
mod key;
mod mods;
mod translate;

pub use composing::Composing;
pub use key::{KEY_1, KEY_9, Key};
pub use mods::Mods;
pub use translate::translate;

#[cfg(test)]
mod tests;
