//! The page a password buffer owns.

/// The size of the page a buffer owns (`align` takes a literal, so a test pins the two together).
pub(super) const SIZE: usize = 4096;

/// The buffer on a page of its own: `align(4096)` also pads the size to 4096. `munlock` works on
/// whole pages and is not counted, so a buffer that shared its page would be unlocked by the drop
/// of its neighbour (the card's field holds two). The layout assumes 4 KiB pages (a test says so).
/// The page is behind a `Box`, so moving a `Secret` moves a pointer.
#[repr(C, align(4096))]
pub(super) struct Page<const N: usize>(pub(super) [u8; N]);
