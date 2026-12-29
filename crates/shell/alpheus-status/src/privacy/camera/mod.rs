//! A camera opened outside PipeWire: who holds a `video*` device, and what a device event means.
//!
//! Never: open anything under the device folder (it is only watched, `/proc` only read), change a file,
//!   count events, or start a thread, a process or a command.
//! See: docs/features/privacy.md, docs/decisions.md ("The camera is read from `/proc` after a trigger,
//!   never counted")

use crate::privacy::holders::Holders as _;
use alpheus_sources::sound::pipewire::sound::drawable;
use alpheus_vocab::privacy::indicator::Indicator;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

pub mod camera_watch;
pub mod record;

/// A trigger is followed by one scan this long after it, so that an open and its close, or a burst,
/// are scanned once.
pub const SCAN_DEBOUNCE: Duration = Duration::from_millis(300);

/// A burst of triggers is scanned at the latest this long after its first one, however often a
/// process keeps opening and closing a node. See docs/decisions.md, "A burst of camera triggers is
/// scanned at most one second after its first".
pub const SCAN_MAX_WAIT: Duration = Duration::from_secs(1);

/// Processes, open files per process, and open files over all processes, that one scan looks at, at
/// most. The total keeps the scan, which runs on the loop, near the decisions.md budget whatever
/// the processes of the user hold: a workstation's own is about 4,500 descriptors, about 1 us each.
pub const MAX_PIDS: usize = 4096;

pub const MAX_FDS: usize = 4096;

pub const MAX_TOTAL_FDS: usize = 32768;

/// Holders that are not an app's own use: PipeWire and its session manager hold the node for the
/// clients PipeWire's own graph already names. See docs/decisions.md, "PipeWire's own hold on a
/// camera adds no name".
const DROPPED: [&str; 2] = ["pipewire", "wireplumber"];

/// What one scan found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// The holders of a video node.
    pub camera: Indicator,
    /// A bound cut the scan short: some processes or descriptors were not looked at.
    pub bounded: bool,
}

/// When the scan runs for a trigger at `now`, the burst having begun at `first`: the debounce
/// after this trigger, never later than `SCAN_MAX_WAIT` after the burst's first one.
pub fn scan_deadline(first: Instant, now: Instant) -> Instant {
    (now + SCAN_DEBOUNCE).min(first + SCAN_MAX_WAIT)
}

/// Whether a node name is one the watch cares about: it starts with `video`.
pub fn is_video(name: &[u8]) -> bool {
    name.starts_with(b"video")
}

/// `scan_bounded` with the production bounds.
pub fn scan(proc_dir: &Path, dev_dir: &Path, uid: u32, self_pid: u32) -> Scan {
    scan_bounded(proc_dir, dev_dir, uid, self_pid, MAX_PIDS, MAX_FDS, MAX_TOTAL_FDS)
}

/// The holders of a `video*` node in `dev_dir`, among the processes of `uid` (never `self_pid`,
/// PipeWire or WirePlumber). Every error (a process gone, a directory unreadable) skips its entry,
/// and no error is logged. At most `max_pids` processes, `max_fds` descriptors each and `max_total`
/// descriptors in all are looked at; `bounded` says a bound cut the scan short. A holder found
/// before the cut stays in `camera`.
pub fn scan_bounded(proc_dir: &Path, dev_dir: &Path, uid: u32, self_pid: u32, max_pids: usize, max_fds: usize, max_total: usize) -> Scan {
    let mut out = Scan::default();
    let Ok(entries) = fs::read_dir(proc_dir) else {
        return out;
    };
    let mut seen = 0;
    let mut budget = max_total;
    for entry in entries.flatten() {
        // Only the entries of `proc_dir` named by a number are processes.
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        if seen == max_pids {
            out.bounded = true;
            break;
        }
        seen += 1;
        if pid == self_pid {
            continue;
        }
        // Other users' `fd` directories are unreadable anyway: only the processes
        // of `uid` are looked at.
        let dir = entry.path();
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.uid() == uid => {}
            _ => continue,
        }
        let (holds, cut) = holds_video(&dir.join("fd"), dev_dir, max_fds, &mut budget);
        out.bounded |= cut;
        if cut && budget == 0 {
            break;
        }
        if !holds {
            continue;
        }
        // The holder's name is its `comm`, cleaned. A process that is dropped adds nothing; one
        // whose `comm` cannot be read, or cleans to nothing, is a holder with no name.
        let name = match fs::read_to_string(dir.join("comm")) {
            Ok(comm) => Some(drawable(&comm)),
            Err(_) => None,
        };
        match name {
            Some(name) if DROPPED.contains(&name.as_str()) => {}
            Some(name) if !name.is_empty() => out.camera.hold(Some(&name)),
            _ => out.camera.hold(None),
        }
    }
    out
}

/// Whether one of the process's first `max_fds` descriptors links to a `video*` file directly in
/// `dev_dir`, and whether a bound cut the listing; each descriptor looked at is taken from `budget`.
fn holds_video(fd_dir: &Path, dev_dir: &Path, max_fds: usize, budget: &mut usize) -> (bool, bool) {
    let Ok(fds) = fs::read_dir(fd_dir) else {
        return (false, false);
    };
    for (n, fd) in fds.flatten().enumerate() {
        if n == max_fds || *budget == 0 {
            return (false, true);
        }
        *budget -= 1;
        let Ok(target) = fs::read_link(fd.path()) else {
            continue;
        };
        let Some(file) = target.file_name() else {
            continue;
        };
        if is_video(std::os::unix::ffi::OsStrExt::as_bytes(file)) && target.parent() == Some(dev_dir) {
            return (true, false);
        }
    }
    (false, false)
}
