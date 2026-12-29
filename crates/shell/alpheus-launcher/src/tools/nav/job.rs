//! `Job`, what the reader's thread is asked.

use crate::tools::{Counts, StateJob};
use alpheus_common::exec::argv::Argv;
use std::path::PathBuf;

/// What the reader thread is asked: the states of every entry that has one, a `choices_cmd`, or
/// the wallpaper folder's names. A choices or folder job carries the token of the open it answers:
/// a delivery with another token is stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// The entries to read, and the counts of the slices already read (none for a first slice).
    States(Vec<StateJob>, Counts),
    Choices {
        entry: usize,
        position: usize,
        argv: Argv,
        token: u64,
    },
    /// The wallpaper built-in's level: `dir`'s image names, answered as a choices read.
    Folder {
        entry: usize,
        dir: PathBuf,
        token: u64,
    },
}
