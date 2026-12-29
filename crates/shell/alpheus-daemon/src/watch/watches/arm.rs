//! Arming one target: its directory, or its parent while the directory does not exist.

use super::{ArmError, PARENT_MASK};
use crate::watch::scan::On;
use alpheus_base::sys::inotify::Inotify;
use std::io;
use std::path::Path;

/// The directory (with `mask`), or its parent when the directory does not exist.
pub(super) fn arm(fd: &Inotify, dir: &Path, mask: u32, keep: Option<i32>) -> Result<On, ArmError> {
    arm_with(fd, dir, mask, keep, || {})
}

/// `arm`, with `between` run after the directory was found missing and before its parent is watched:
/// the window a test fills by creating the directory.
pub(super) fn arm_with(fd: &Inotify, dir: &Path, mask: u32, keep: Option<i32>, between: impl FnOnce()) -> Result<On, ArmError> {
    match fd.add(dir, mask) {
        Ok(wd) => Ok(On::Dir(wd)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let Some(parent) = dir.parent() else {
                return Err(ArmError { reason: "no parent directory to wait in".into() });
            };
            between();
            let parent_wd = fd.add(parent, PARENT_MASK).map_err(|e| ArmError { reason: alpheus_base::log::kind_word(e.kind()).into() })?;
            // The directory may have appeared between the two calls, before the parent could tell:
            // looked for once more now that the parent is watched, so its creation is never missed. Once
            // found (or refused), the parent's watch is dropped, unless its descriptor is the other
            // target's (inotify gives one per inode).
            let drop_parent = || {
                if keep != Some(parent_wd) {
                    fd.rm(parent_wd);
                }
            };
            match fd.add(dir, mask) {
                Ok(wd) => {
                    drop_parent();
                    Ok(On::Dir(wd))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(On::Parent(parent_wd)),
                // Anything else cannot be waited out: an error, never a silent wait in the parent.
                Err(e) => {
                    drop_parent();
                    Err(ArmError { reason: alpheus_base::log::kind_word(e.kind()).into() })
                }
            }
        }
        Err(e) => Err(ArmError { reason: alpheus_base::log::kind_word(e.kind()).into() }),
    }
}
