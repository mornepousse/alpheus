//! `Mode`, which half of a theme is in effect.

/// Which half of a theme is in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}
