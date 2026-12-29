//! `Format`, the pixel layouts a capture is read in.
//!
//! Never: name the protocol; log.
//! See: docs/features/captures.md

/// The pixel layouts a capture is read in (little-endian shm words). `wl_shm` guarantees the first
/// two; the others are what wlroots sometimes announces first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Bytes B, G, R, A.
    Argb8888,
    /// Bytes B, G, R, unused.
    Xrgb8888,
    /// Bytes R, G, B, A.
    Abgr8888,
    /// Bytes R, G, B, unused.
    Xbgr8888,
}

impl Format {
    /// One pixel's four bytes as RGBA. An `X` format has no alpha: opaque.
    pub(super) fn rgba(self, p: [u8; 4]) -> [u8; 4] {
        match self {
            Format::Argb8888 => [p[2], p[1], p[0], p[3]],
            Format::Xrgb8888 => [p[2], p[1], p[0], 255],
            Format::Abgr8888 => p,
            Format::Xbgr8888 => [p[0], p[1], p[2], 255],
        }
    }
}
