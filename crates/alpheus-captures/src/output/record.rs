//! The screen recording: the recorder child, started, stopped with SIGINT, judged by its file.
//!
//! The recorder is alpheus's own child; it is judged by the file it leaves.
//!
//! Never: signal anything but the recorder it started, nor a process found by name; write over a
//! file of the user; log or panic (never the file's name or path).
//! See: docs/features/captures.md, docs/decisions.md ("Recording is the external tool's, driven and
//! stopped by alpheus")

use crate::output::paths::numbered;
use crate::output::tools::{GEOMETRY, OUT};
use crate::steps::finish::Finish;
use alpheus_base::sys::argv::fill;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::watched::Watched;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// How long the daemon's shutdown waits for the recorder to finish its file after SIGINT. See
/// docs/decisions.md, "Recording is the external tool's, driven and stopped by alpheus".
pub const STOP_LIMIT: Duration = Duration::from_secs(2);

/// Whether a recording runs. The signal guard reads it (`startup/run/mod.rs`): a daemon asked to stop while
/// it records is given `STOP_LIMIT` more before its exit is forced, so the recorder can finish.
pub static LIVE: AtomicBool = AtomicBool::new(false);

/// The most numbered tries for a taken name: past it the recording does not start.
const MAX_TRIES: u32 = 99;

/// The recorder running, and the file it writes.
pub struct Recording {
    child: Box<dyn Watched>,
    path: PathBuf,
    name: String,
}

/// A name in `dir` (made when missing) that no file holds: `name`, else `name` numbered. None when
/// the folder cannot be made or every try is taken. The recorder creates the file; a file another
/// program makes between this look and its start is the recorder's to refuse.
pub fn free_path(dir: &Path, name: &str) -> Option<(PathBuf, String)> {
    std::fs::create_dir_all(dir).ok()?;
    for n in std::iter::once(0).chain(2..=MAX_TRIES) {
        let candidate = numbered(name, n);
        let path = dir.join(&candidate);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some((path, candidate)),
            // Taken, or unreadable: never this one.
            _ => continue,
        }
    }
    None
}

impl Recording {
    /// Starts `template` (`[captures] record`) recording `geometry` (`x,y wxh`) into a free name
    /// like `name` in `dir`. None when no name is free or the recorder cannot start.
    pub fn start(exec: &dyn Executor, template: &[String], geometry: &str, dir: &Path, name: &str) -> Option<Recording> {
        let (path, name) = free_path(dir, name)?;
        let argv = fill(template, &[(GEOMETRY, geometry), (OUT, &path.to_string_lossy())]);
        let (program, args) = argv.split_first()?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let child = exec.spawn_watched(program, &args, None).ok()?;
        Some(Recording { child, path, name })
    }

    /// The descriptor that turns readable when the recorder ends, for the loop to watch.
    pub fn exit_fd(&self) -> Option<std::os::fd::OwnedFd> {
        self.child.exit_fd()
    }

    /// SIGINT to the recorder (its own process group, nothing else): it finishes its file and exits.
    /// False when it has already ended.
    pub fn stop(&mut self) -> bool {
        self.child.interrupt()
    }

    /// The recorder's end, once it has ended (None while it records).
    pub fn try_exit(&mut self) -> Option<Option<i32>> {
        self.child.try_exit()
    }

    /// The ending of a recorder that exited with `exit` (None: ended by a signal): saved when it
    /// exited 0 and its file holds something; otherwise failed, and an empty file it left is removed
    /// (a file with something in it stays: it is the user's recording, however it ended).
    pub fn finish(self, exit: Option<i32>) -> Finish {
        let size = match std::fs::symlink_metadata(&self.path) {
            Ok(meta) if meta.is_file() => Some(meta.len()),
            _ => None,
        };
        if size == Some(0) {
            let _ = std::fs::remove_file(&self.path);
        }
        match (exit, size) {
            (Some(0), Some(len)) if len > 0 => Finish::Recorded(self.name),
            _ => Finish::RecordFailed,
        }
    }

    /// The daemon stops: SIGINT, then at most `limit` for the recorder to finish its file, then the
    /// ending. None when the recorder still runs past the limit: it was interrupted and may still be
    /// writing the end of its file, so it is let go (`Watched::release`), never killed, which would
    /// leave the file unplayable; the file is left as it is.
    pub fn end_at_shutdown(mut self, limit: Duration) -> Option<Finish> {
        self.child.interrupt();
        if let Some(exit) = self.child.wait_exit(limit) {
            Some(self.finish(exit))
        } else {
            self.child.release();
            None
        }
    }
}
