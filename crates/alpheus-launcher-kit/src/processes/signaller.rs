//! `Signaller`, what sends a signal, and the checks made before it is asked.

use super::excluded::Excluded;
use super::sig::Sig;
use super::signal_error::SignalError;

/// How a signal is sent and a start time read: the real one in `app/mod.rs`, a recorder in tests.
pub trait Signaller {
    fn signal(&self, pid: i32, sig: Sig) -> Result<(), SignalError>;
    /// The process's start time (`stat` field 22) now; None when it is gone.
    fn start_time(&self, pid: i32) -> Option<u64>;
}

/// Sends `sig` to `pid` only if it still started at `start`, the time it was listed with, and it is
/// not one of `excluded` (the list never offers those, and a refusal here is the second line).
pub fn send(signaller: &dyn Signaller, pid: i32, start: u64, sig: Sig, excluded: &Excluded) -> Result<(), SignalError> {
    // kill(2) with 0, -1 or a negative pid reaches a group or everything; 1 is init.
    if pid <= 1 {
        return Err(SignalError::Other);
    }
    if excluded.pids.contains(&pid) {
        return Err(SignalError::Denied);
    }
    match signaller.start_time(pid) {
        None => Err(SignalError::Gone),
        Some(now) if now != start => Err(SignalError::Reused),
        Some(_) => signaller.signal(pid, sig),
    }
}
