//! Files on disk: the state files and their hardened writer, a folder's images, a test's temp folder.
//!
//! The state files are small; a folder's images are listed by name.

pub mod images;
pub mod state_file;
#[cfg(any(test, feature = "testing"))]
#[allow(clippy::unwrap_used, reason = "test helpers: a broken fixture must fail its test")]
pub mod testing;

#[cfg(test)]
mod tests;
