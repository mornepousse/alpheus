//! `CallId`, the handle of a call that waits for its answer.

/// A call's identity: the serial libdbus gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CallId(pub u32);
