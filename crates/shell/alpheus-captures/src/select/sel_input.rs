//! `SelInput`, what the surface tells the selection.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use crate::select::sel_key::SelKey;
use alpheus_surface::keys::mods::Mods;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelInput {
    Press(i32, i32),
    Motion(i32, i32),
    Release,
    Key(SelKey, Mods),
}
