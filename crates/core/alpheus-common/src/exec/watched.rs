//! `Watched`, a program started by `spawn_watched` and held until it is reaped.

use std::time::Duration;

/// A program started by `spawn_watched`. It is our child until it is reaped here, so its pid, which
/// is also its process group's, cannot be reused while this lives: a signal sent through it never
/// reaches a stranger. Dropping it while the program runs kills the program's group (SIGKILL) and
/// reaps it, unless it was released (`release`).
pub trait Watched: Send {
    /// A descriptor that turns readable once the program has ended (a duplicate of its pidfd), for an
    /// event loop to watch; None where there is none (the fakes).
    fn exit_fd(&self) -> Option<std::os::fd::OwnedFd>;
    /// Its end once it has ended: `Some(code)`, the code None when a signal ended it; None while it
    /// runs. The first call that sees the end reaps it; the later ones give the same answer.
    fn try_exit(&mut self) -> Option<Option<i32>>;
    /// Sends SIGINT to the program's own process group (the program and what it started, never
    /// another group), then SIGCONT, so a paused program acts on it. False when it has already
    /// ended: nothing is sent.
    fn interrupt(&mut self) -> bool;
    /// Sends SIGTERM to the program's own process group, then SIGCONT, as `interrupt` does with
    /// SIGINT: asks it to end, paused or not. False when it has already ended: nothing is sent.
    fn terminate(&mut self) -> bool;
    /// Sends SIGSTOP to the program's own process group (it keeps its place, say a sentence being
    /// played). `interrupt` and `terminate` wake it to end it, and a drop's SIGKILL needs no waking.
    /// False when it has already ended: nothing is sent.
    fn pause(&mut self) -> bool;
    /// Sends SIGCONT to the program's own process group: it runs on from where `pause` stopped it.
    /// False when it has already ended: nothing is sent.
    fn resume(&mut self) -> bool;
    /// Waits at most `limit` for the program's end (on its descriptor: no busy loop), then answers
    /// as `try_exit`. Blocks: only where blocking is the point (the daemon's shutdown).
    fn wait_exit(&mut self, limit: Duration) -> Option<Option<i32>>;
    /// The program's process id while it is our child (not yet reaped); None for the fakes that
    /// give none. It is also its process group's: what a compositor's window `pid` is compared to.
    fn pid(&self) -> Option<u32> {
        None
    }
    /// Lets the program run on with nobody watching: the handle goes without the kill a drop sends.
    /// For the daemon's shutdown, once a recorder it interrupted has had its time and may still be
    /// finishing its file: a kill would leave the file unplayable. The program is not reaped here; it
    /// stays our child until it ends or we exit. Releasing a paused program leaves it stopped: resume
    /// it first if it must run on.
    fn release(self: Box<Self>);
}
