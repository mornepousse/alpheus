//! `Watches`, the one inotify instance and its two targets: the config directory and the Shield flag's.

use crate::watch::scan::{Batch, On, scan};
use alpheus_base::log::write as log;
use alpheus_base::sys::inotify::Inotify;
use arm::arm;
use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// On the config directory: the four events, plus the directory itself going away.
const DIR_MASK: u32 = libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;
/// On its parent, while it does not exist: it being created or moved in.
const PARENT_MASK: u32 = libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_ONLYDIR;
/// On the Shield flag's directory: the flag's name appearing, going or being
/// renamed, and the directory itself going away.
const FLAG_DIR_MASK: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;

/// One watched directory: what its descriptor is on.
struct Target {
    dir: PathBuf,
    on: On,
}

impl Target {
    fn dir_name(&self) -> Vec<u8> {
        self.dir.file_name().map(|n| n.as_bytes().to_vec()).unwrap_or_default()
    }
}

/// The Shield flag's directory and the flag's name in it.
struct ShieldTarget {
    target: Target,
    flag_name: Vec<u8>,
}

/// Why a target could not be armed: a fixed word for the OS reason (`log::kind_word`), never a path
/// (the theme's and the Shield's lines alike: the config directory and the flag's can name the user).
#[derive(Debug)]
struct ArmError {
    reason: String,
}

/// The one inotify instance and its watches: the config directory (the theme files) and, with
/// `[shield]` configured, the Shield flag's directory. Each target arms and
/// fails on its own.
pub(crate) struct Watches {
    fd: Inotify,
    theme: Option<Target>,
    shield: Option<ShieldTarget>,
}

impl Watches {
    /// inotify on `theme_dir` (or on its parent while it does not exist) and, with a `flag`, on the
    /// flag's directory. Err only when inotify itself is unavailable; a target that cannot be
    /// armed logs its own line and is left out, the other unaffected.
    pub(crate) fn start(theme_dir: &Path, flag: Option<&Path>) -> Result<Watches, String> {
        let fd = Inotify::new()?;
        let theme = match arm(&fd, theme_dir, DIR_MASK, None) {
            Ok(on) => Some(Target { dir: theme_dir.to_path_buf(), on }),
            Err(e) => {
                log(&format!("theme: {}; theme files read at startup only", e.reason));
                None
            }
        };
        let shield = flag.and_then(|flag| {
            let (dir, name) = (flag.parent()?, flag.file_name()?);
            match arm(&fd, dir, FLAG_DIR_MASK, theme.as_ref().and_then(|t| t.on.wd())) {
                Ok(on) => Some(ShieldTarget { target: Target { dir: dir.to_path_buf(), on }, flag_name: name.as_bytes().to_vec() }),
                Err(e) => {
                    log(&shield_unwatched_line(&e));
                    None
                }
            }
        });
        let mut w = Watches { fd, theme, shield };
        w.settle();
        Ok(w)
    }

    /// Two descriptors that are one (an alias the paths do not show): inotify keeps one watch per
    /// inode, so the second `add` replaced the first one's mask. The shield target is dropped, the
    /// theme's mask put back, and the degraded mode applies.
    fn settle(&mut self) {
        let shared = match (&self.theme, &self.shield) {
            (Some(t), Some(s)) => t.on.wd().is_some() && t.on.wd() == s.target.on.wd(),
            _ => false,
        };
        if !shared {
            return;
        }
        self.shield = None;
        let restored = self.theme.as_ref().map(|t| {
            let (path, mask) = match t.on {
                On::Parent(_) => (t.dir.parent().unwrap_or(&t.dir), PARENT_MASK),
                _ => (t.dir.as_path(), DIR_MASK),
            };
            self.fd.add(path, mask).is_ok()
        });
        if restored == Some(false) {
            // The theme's directory went in between: wait for it again as at any loss.
            log("theme: mask not restored; watching again");
            self.rearm_theme();
        }
        log("shield: flag not watched (shares the config directory's watch)");
    }

    pub(crate) fn shield_armed(&self) -> bool {
        self.shield.as_ref().is_some_and(|s| s.target.on != On::Nothing)
    }

    #[cfg(test)]
    fn theme_on(&self) -> On {
        self.theme.as_ref().map_or(On::Nothing, |t| t.on)
    }

    #[cfg(test)]
    fn shield_on(&self) -> On {
        self.shield.as_ref().map_or(On::Nothing, |t| t.target.on)
    }

    pub(crate) fn theme_armed(&self) -> bool {
        self.theme.as_ref().is_some_and(|t| t.on != On::Nothing)
    }

    /// A duplicate of the inotify fd for the event loop (the same instance: reading either drains both).
    pub(crate) fn watch_fd(&self) -> io::Result<OwnedFd> {
        self.fd.watch_fd()
    }

    /// Reads every queued record (until EAGAIN) and folds them into one batch; watches anew the
    /// directory that came or went.
    pub(crate) fn drain(&mut self) -> Batch {
        let mut batch = Batch::default();
        let theme_name = self.theme.as_ref().map(Target::dir_name);
        let theme_dir = self.theme.as_ref().map(|t| t.dir.clone());
        let is_link = move |f: &[u8]| theme_dir.as_ref().is_some_and(|d| is_symlink(&d.join(OsStr::from_bytes(f))));
        let theme_scan = self.theme.as_ref().zip(theme_name.as_deref()).map(|(t, n)| (t.on, n));
        let shield_name = self.shield.as_ref().map(|s| s.target.dir_name());
        let shield_scan = self.shield.as_ref().zip(shield_name.as_deref()).map(|(s, n)| (s.target.on, n, s.flag_name.as_slice()));
        self.fd.drain(|chunk| {
            let b = scan(chunk, theme_scan, shield_scan, &is_link);
            batch.theme |= b.theme;
            batch.rearm |= b.rearm;
            batch.shield |= b.shield;
            batch.shield_rearm |= b.shield_rearm;
        });
        if batch.rearm {
            self.rearm_theme();
        }
        if batch.shield_rearm {
            self.rearm_shield();
        }
        if batch.rearm || batch.shield_rearm {
            self.settle();
        }
        batch
    }

    fn rearm_theme(&mut self) {
        let keep = self.shield.as_ref().and_then(|s| s.target.on.wd());
        let Some(t) = self.theme.as_mut() else { return };
        if let Some(wd) = t.on.wd() {
            self.fd.rm(wd);
        }
        t.on = match arm(&self.fd, &t.dir, DIR_MASK, keep) {
            Ok(on) => on,
            Err(e) => {
                log(&format!("theme: {}; theme files no longer watched", e.reason));
                On::Nothing
            }
        };
    }

    fn rearm_shield(&mut self) {
        let keep = self.theme.as_ref().and_then(|t| t.on.wd());
        let Some(s) = self.shield.as_mut() else { return };
        if let Some(wd) = s.target.on.wd() {
            self.fd.rm(wd);
        }
        s.target.on = match arm(&self.fd, &s.target.dir, FLAG_DIR_MASK, keep) {
            Ok(on) => on,
            Err(e) => {
                log(&shield_unwatched_line(&e));
                On::Nothing
            }
        };
    }
}

fn is_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// inotify follows a symlinked config directory to its target (the Nix store, with home-manager),
/// so replacing the link is never seen: one line at start says so.
pub(super) fn symlink_line(dir: &Path) -> Option<String> {
    is_symlink(dir).then(|| "theme: the config directory is a symlink; replacing it is not seen until restart".to_string())
}

/// The Shield's log line for a flag that cannot be watched: the reason, never a path.
fn shield_unwatched_line(e: &ArmError) -> String {
    format!("shield: flag not watched ({})", e.reason)
}

mod arm;

#[cfg(test)]
mod tests;
