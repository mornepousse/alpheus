//! `Picture`, a square grid of dark and light modules the card draws: a QR code, which is a secret.
//!
//! It carries a Wi-Fi password.
//!
//! Never:
//! - derive `Debug` or `Clone` on `Picture`: its modules are the payload;
//! - leave the modules behind when it is dropped: `Drop` wipes them.
//!
//! See: docs/features/network.md.

use crate::secret::wipe_bytes;

pub mod picture_view;

/// Light modules round the code, on every side (the QR specification's quiet zone).
pub const QUIET: u16 = 4;
/// The smallest module side, physical px: below it a phone's camera loses the code.
pub const MIN_MODULE_PX: u32 = 3;

pub struct Picture {
    size: u16,
    dark: Vec<u8>,
}

impl Picture {
    /// A `size` × `size` grid, row by row; `None` unless `dark` holds exactly `size²` modules.
    pub fn new(size: u16, dark: impl Iterator<Item = bool>) -> Option<Picture> {
        let want = usize::from(size) * usize::from(size);
        let mut modules = Vec::with_capacity(want);
        for d in dark.take(want + 1) {
            modules.push(u8::from(d));
        }
        if modules.len() != want {
            wipe_bytes(&mut modules);
            return None;
        }
        Some(Picture { size, dark: modules })
    }

    pub fn size(&self) -> u16 {
        self.size
    }

    /// Whether the module at (`x`, `y`) is dark; light outside the grid.
    pub fn dark(&self, x: u16, y: u16) -> bool {
        x < self.size && y < self.size && self.dark[usize::from(y) * usize::from(self.size) + usize::from(x)] != 0
    }
}

impl Picture {
    /// Zeroes the modules, whatever the grid held.
    fn wipe(&mut self) {
        wipe_bytes(&mut self.dark);
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// The side of a module, physical px, for `room_px` of width and a grid of `size` modules: a whole
/// number, `MIN_MODULE_PX` at least (the card then widens), the quiet zone counted on both sides.
pub fn module_px(room_px: u32, size: u16) -> u32 {
    (room_px / (u32::from(size) + 2 * u32::from(QUIET))).max(MIN_MODULE_PX)
}

#[cfg(test)]
mod tests;
