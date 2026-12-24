//! A password's only home: the buffer on a locked page of its own, and the wipe of any bytes
//! that held one (`buffer`).
//!
//! Never: a second type that holds a password; every program names this one.
//! See: docs/decisions.md ("One password buffer"), docs/features/polkit.md

pub mod buffer;
