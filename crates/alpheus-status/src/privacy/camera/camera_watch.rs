//! `CameraWatch`, the inotify instance on the device folder and on each of its video nodes.

use crate::privacy::camera::is_video;
use crate::privacy::camera::record::Record;
use crate::privacy::camera::record::classify;
use alpheus_base::log::write as log;
use alpheus_base::sys::inotify::Inotify;
use alpheus_base::sys::inotify::events::Events;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::path::PathBuf;

/// Video nodes watched at most.
pub const MAX_DEVICE_WATCHES: usize = 64;

/// An open or a close on a watched node.
pub(in crate::privacy) const NODE_MASK: u32 = libc::IN_OPEN | libc::IN_CLOSE_WRITE | libc::IN_CLOSE_NOWRITE;

/// On `dev_dir`: names appearing, going, or changing their attributes (udev giving a node its group).
const DIR_MASK: u32 = libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB | libc::IN_ONLYDIR;

/// The inotify instance on `dev_dir` and on each of its `video*` nodes: an open or a close of a node
/// is a trigger, never a count. Nothing under `dev_dir` is ever opened, only watched. It is a second
/// instance, apart from the theme watch's, so that the two keep their own lifetimes.
pub struct CameraWatch {
    fd: Inotify,
    dev_dir: PathBuf,
    dev_wd: i32,
    /// Watch descriptor of a node to its name; one entry per distinct watched node.
    nodes: HashMap<i32, String>,
    /// Names whose watch was refused (root-only until udev gives the node its group): retried on
    /// their next `IN_ATTRIB` or `IN_CREATE`, forgotten on `IN_DELETE`.
    pending: HashSet<String>,
    limit_logged: bool,
}

impl CameraWatch {
    /// Watches `dev_dir`, then every `video*` node in it. Err: why `dev_dir` cannot be watched, as a log
    /// line's words (never its path nor the OS message).
    pub fn start(dev_dir: &Path) -> Result<CameraWatch, String> {
        let fd = Inotify::new()?;
        let dev_wd = fd
            .add(dev_dir, DIR_MASK)
            .map_err(|e| format!("cannot watch the device directory ({})", alpheus_base::log::kind_word(e.kind())))?;
        let mut w =
            CameraWatch { fd, dev_dir: dev_dir.to_path_buf(), dev_wd, nodes: HashMap::new(), pending: HashSet::new(), limit_logged: false };
        let entries =
            fs::read_dir(dev_dir).map_err(|e| format!("cannot list the device directory ({})", alpheus_base::log::kind_word(e.kind())))?;
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if is_video(name.as_bytes()) {
                w.watch_node(name);
            }
        }
        Ok(w)
    }

    /// A duplicate of the inotify fd for the event loop (the same instance).
    pub fn watch_fd(&self) -> io::Result<OwnedFd> {
        self.fd.watch_fd()
    }

    /// Distinct video nodes watched.
    pub fn watched(&self) -> usize {
        self.nodes.len()
    }

    /// Reads every queued record (until EAGAIN); true when any asks for a scan.
    pub fn drain(&mut self) -> bool {
        let mut trigger = false;
        // The records are classified while the inotify instance is borrowed; they are acted on
        // afterwards, when `self` is free to change.
        let (fd, dev_wd) = (&self.fd, self.dev_wd);
        let mut records = Vec::new();
        fd.drain(|chunk| records.extend(Events(chunk).map(|ev| classify(&ev, dev_wd))));
        for record in records {
            match record {
                Record::Trigger => trigger = true,
                Record::Appeared(name) => {
                    self.watch_node(&name);
                    trigger = true;
                }
                Record::Gone(name) => {
                    self.forget(&name);
                    trigger = true;
                }
                Record::Ignored => {}
            }
        }
        trigger
    }

    /// Adds the node watch. The kernel returns the same descriptor for the same inode, so a node
    /// already watched is not counted twice; a refusal goes to `pending`.
    fn watch_node(&mut self, name: &str) {
        match self.fd.add(&self.dev_dir.join(name), NODE_MASK) {
            Ok(wd) => {
                self.pending.remove(name);
                if self.nodes.contains_key(&wd) {
                    self.nodes.insert(wd, name.to_string());
                } else if self.nodes.len() >= MAX_DEVICE_WATCHES {
                    self.fd.rm(wd);
                    if !self.limit_logged {
                        self.limit_logged = true;
                        log(&format!("privacy: device watch limit reached ({MAX_DEVICE_WATCHES})"));
                    }
                } else {
                    self.nodes.insert(wd, name.to_string());
                }
            }
            Err(e) => {
                let refused = matches!(e.raw_os_error(), Some(libc::EACCES | libc::EPERM));
                // A name already pending was reported (or is an expected refusal) the first time.
                if self.pending.insert(name.to_string()) && !refused {
                    log(&format!("privacy: camera devices not watched ({word})", word = alpheus_base::log::error_word(&e)));
                }
            }
        }
    }

    /// The name went: its watch is dropped by the kernel (IN_IGNORED, then ignored by `classify`).
    fn forget(&mut self, name: &str) {
        self.pending.remove(name);
        self.nodes.retain(|_, n| n != name);
    }
}
