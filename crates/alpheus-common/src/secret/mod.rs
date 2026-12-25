//! A password's only home: its locked buffer, and the wipe of any bytes that held one.
//!
//! The buffer is on a locked page of its own (`buffer`).
//!
//! Never: a second type that holds a password; every program names this one.
//! See: docs/decisions.md ("One password buffer"), docs/features/polkit.md

pub mod buffer;
