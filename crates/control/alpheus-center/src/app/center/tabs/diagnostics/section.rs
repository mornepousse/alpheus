//! `Section`, one block of the Diagnostics tab: its data and whether it is folded.

use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::result::BResult;

/// A list read again and again: the last good one is kept when a read fails, with its error, so a
/// broken tool never shows a stale list dressed as fresh (the view draws the error above it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section<T> {
    /// None until a read has succeeded.
    pub items: Option<Vec<T>>,
    pub error: Option<BackendError>,
}

impl<T> Default for Section<T> {
    fn default() -> Self {
        Section { items: None, error: None }
    }
}

impl<T> Section<T> {
    /// Keeps a successful read, or keeps the last good list and remembers why this read failed.
    pub fn set(&mut self, r: BResult<Vec<T>>) {
        match r {
            Ok(v) => {
                self.items = Some(v);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// The last good list (empty before the first one).
    pub fn list(&self) -> &[T] {
        self.items.as_deref().unwrap_or(&[])
    }

    /// The tool is not installed: the section says so and has no selectable row.
    pub fn missing(&self) -> bool {
        matches!(self.error, Some(BackendError::Missing { .. }))
    }

    /// Nothing has been read yet, and nothing has failed.
    pub fn loading(&self) -> bool {
        self.items.is_none() && self.error.is_none()
    }
}
