//! `Seen`, what a press of a door looks at, and the time a new terminal is given.

use alpheus_compositor::state::compositor_state::CompositorState;
use std::time::Duration;

/// How long a terminal just started is given to map its window: a press in that time that finds
/// no window of ours waits for it instead of starting a second terminal (a terminal takes about
/// 150 ms to show; sway's key repeat comes faster still).
pub const GRACE: Duration = Duration::from_secs(1);

/// What a press looks at: our child, the compositor's windows, the window's busy lock.
pub struct Seen<'a> {
    /// The terminal the daemon started still runs.
    pub ours_alive: bool,
    /// Our terminal's process id, when it is running and the executor gives one.
    pub ours_pid: Option<u32>,
    /// The compositor's windows; None until it answered or when it gives none.
    pub compositor: Option<&'a CompositorState>,
    /// A tool runs inside the window (its busy lock is held).
    pub busy: bool,
    /// Our terminal was started less than `GRACE` ago: its window may not be mapped yet.
    pub young: bool,
}
