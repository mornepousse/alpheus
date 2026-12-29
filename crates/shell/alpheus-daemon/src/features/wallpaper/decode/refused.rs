//! Why a file gives no wallpaper, and the limits a header is held to.

/// A header wider or taller than this is refused before anything is allocated.
pub const MAX_SIDE: u32 = 16384;
/// The decoded image's most bytes (also given to both decoders).
pub const MAX_DECODED: usize = 64 << 20;

/// Why a file gives no wallpaper (a fixed word for the caller's log).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Unreadable,
    NotAFile,
    TooLarge,
    NotAnImage,
    Unsupported,
}

/// `TooLarge` when a side exceeds `MAX_SIDE` or `width * height * channels` exceeds `MAX_DECODED`.
pub(super) fn too_large(width: u32, height: u32, channels: u64) -> Result<(), Refused> {
    let bytes = u64::from(width) * u64::from(height) * channels;
    if width > MAX_SIDE || height > MAX_SIDE || bytes > MAX_DECODED as u64 {
        return Err(Refused::TooLarge);
    }
    Ok(())
}
