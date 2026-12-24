//! `Hit`, one ranked row: its source, its match score and its frecency.

use crate::matching::source::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub source: Source,
    pub score: u32,
    pub frecency: u32,
}
