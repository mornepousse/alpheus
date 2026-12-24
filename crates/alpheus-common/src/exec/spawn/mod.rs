//! How `SystemExecutor` starts a child and waits for it: pipes read, detached starts, watched starts.

pub(super) mod collect;
pub(super) mod detached;
pub(super) mod pre_exec;
mod start_watched;
