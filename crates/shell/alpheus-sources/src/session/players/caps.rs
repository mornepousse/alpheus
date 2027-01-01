//! `Caps`, what a player says it can do now.

/// What a player says it can do now (MPRIS `CanPlay`, `CanPause`, `CanGoNext`, `CanGoPrevious`, `CanSeek`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Caps {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
}
