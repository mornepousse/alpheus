//! The one inotify wrapper: a watch instance, its descriptor, and the records read from it.
//!
//! Two features watch files, and each owns one instance of this: the theme's watch (`watch/watches/mod.rs`,
//! which carries the Shield's flag too) and the camera's (`privacy/camera.rs`). The descriptor is
//! non-blocking and close-on-exec, it sits on the event loop, and `drain` reads it until the queue
//! is empty, so the loop is not woken again for records already read. A truncated tail is dropped
//! rather than read past.
//!
//! Never:
//! - write to the file system: this only watches (`the_theme_and_camera_watches_only_read` checks
//!   this file, `watch/` and `privacy/camera.rs`, and that no other file of the daemon names
//!   inotify);
//! - panic on a malformed record: every field is read through a checked slice.
//!
//! See: docs/features/themes.md (the hot reload), docs/features/privacy.md (the camera watch),
//! docs/decisions.md ("The camera watch is a second inotify instance", "The Shield flag is watched
//! in the theme watch's inotify instance").

use std::ffi::CString;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub mod event;
pub mod events;

/// An inotify instance.
pub struct Inotify {
    fd: OwnedFd,
}

impl Inotify {
    /// A new instance. Err: one line for the log.
    pub fn new() -> Result<Inotify, String> {
        // SAFETY: inotify_init1 only takes flags; it returns a new descriptor or -1.
        let raw = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if raw < 0 {
            return Err(format!("inotify unavailable ({})", crate::log::kind_word(io::Error::last_os_error().kind())));
        }
        // SAFETY: `raw` was just returned by inotify_init1 and belongs to nothing else.
        Ok(Inotify { fd: unsafe { OwnedFd::from_raw_fd(raw) } })
    }

    /// A duplicate of the inotify fd for the event loop (the same instance: reading either drains both).
    pub fn watch_fd(&self) -> io::Result<OwnedFd> {
        self.fd.try_clone()
    }

    /// Watches `path` with `mask`; the watch descriptor.
    pub fn add(&self, path: &Path, mask: u32) -> io::Result<i32> {
        let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: a NUL-terminated path that lives through the call, and this instance's own fd.
        let wd = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), mask) };
        if wd < 0 { Err(io::Error::last_os_error()) } else { Ok(wd) }
    }

    /// Drops this instance's watch `wd`; EINVAL (the kernel already dropped it, IN_IGNORED) is harmless.
    pub fn rm(&self, wd: i32) {
        // SAFETY: removes a watch of this instance by number; nothing is read or written through it.
        unsafe { libc::inotify_rm_watch(self.fd.as_raw_fd(), wd) };
    }

    /// Reads every queued chunk of records (until EAGAIN) and hands each to `f` (see `Events`).
    pub fn drain(&self, mut f: impl FnMut(&[u8])) {
        let mut buf = [0u8; 4096];
        loop {
            // SAFETY: read(2) writes at most `buf.len()` bytes into a buffer this function owns.
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            // -1: EAGAIN (drained) or an error; 0 never comes from inotify. Either way, done.
            let Ok(n) = usize::try_from(n) else { break };
            if n == 0 {
                break;
            }
            f(buf.get(..n).unwrap_or_default());
        }
    }
}
