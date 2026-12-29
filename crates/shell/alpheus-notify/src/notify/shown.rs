//! `Shown`, one bubble to draw.

use crate::notify::entry::Entry;

/// One bubble to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown<'a> {
    pub entry: &'a Entry,
    pub critical: bool,
}
