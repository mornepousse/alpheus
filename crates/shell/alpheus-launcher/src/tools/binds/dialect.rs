//! `Dialect`, the compositor whose config the cheatsheet reads.

/// The compositor whose config is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Mango,
    Sway,
    Hyprland,
    Niri,
}
