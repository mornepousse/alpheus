//! `SelState`, where a selection stands.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use crate::pixels::rect::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelState {
    Selecting,
    Done(Rect),
    Cancelled,
}
