//! Files on disk: the small state files and their hardened writer, a folder's images by name, and
//! the temporary folder of the tests.

pub mod images;
pub mod state_file;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

#[cfg(test)]
mod tests;
