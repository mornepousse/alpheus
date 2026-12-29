//! `Chips`, a row's choices and the one picked.

/// A row's fixed choices as chips, and the picked one.
pub type Chips<'a> = (&'a [String], Option<usize>);
