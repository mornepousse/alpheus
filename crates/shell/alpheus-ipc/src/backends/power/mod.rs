//! What the daemon and the control center share of session power: the actions (`action`), the
//! commands of bar.toml's `[quick]` as both read them (`session_commands`) and the keep-awake
//! toggle. The control center starts them (`alpheus-center`, `backends::power`). There is no
//! Suspend: alpheus never handles sleep.
//!
//! Never:
//! - spell a session command out in code: they are the user's (`[quick]`), with neutral defaults.
//!
//! See: docs/features/control-center.md, docs/decisions.md ("The control center's session actions
//! use bar.toml's `[quick]` commands").

pub mod action;
pub mod keep_awake;
mod raw_toggle;
pub mod session_commands;

#[cfg(test)]
mod tests;
