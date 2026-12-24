//! `Reap`, the seam that reaps a killed child without waiting.

/// One non-blocking wait on `pid`: true once it is reaped (or no child of ours any more), false
/// while it still runs or cannot be reaped yet (a child in uninterruptible sleep outlives SIGKILL
/// until its I/O returns). The seam `Children` takes so a test can play a child that lingers.
pub type Reap = fn(libc::pid_t) -> bool;
