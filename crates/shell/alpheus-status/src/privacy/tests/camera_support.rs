//! What the camera tests share: fake `/proc` and `/dev` trees.

use crate::privacy::camera::Scan;
use crate::privacy::camera::scan;
use alpheus_common::temp_path::TempPath;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

pub(super) const SELF_PID: u32 = 999_999;

/// The user the fake processes belong to: the test's own.
pub(super) fn euid() -> u32 {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() }
}

/// A fake tree: an empty `<root>/proc`, and `<root>/dev/video0`.
pub(super) fn tree(name: &str) -> TempPath {
    let t = TempPath::dir(&format!("cam-{name}"));
    fs::create_dir_all(t.join("proc")).unwrap();
    fs::create_dir_all(t.join("dev")).unwrap();
    fs::write(t.join("dev/video0"), "").unwrap();
    t
}

/// A process holding `target` on fd 3, `comm` written when given.
pub(super) fn proc_with(t: &Path, pid: u32, comm: Option<&str>, target: &Path) {
    let d = t.join("proc").join(pid.to_string());
    fs::create_dir_all(d.join("fd")).unwrap();
    if let Some(c) = comm {
        fs::write(d.join("comm"), c).unwrap();
    }
    symlink(target, d.join("fd/3")).unwrap();
}

/// The scan of a fake tree, as the daemon would run it (the production bounds).
pub(super) fn scan_of(t: &Path) -> Scan {
    scan(&t.join("proc"), &t.join("dev"), euid(), SELF_PID)
}

// ---- CameraWatch ----

/// A temporary directory standing for `/dev`, holding these plain files.
pub(super) fn dev(name: &str, nodes: &[&str]) -> TempPath {
    let t = TempPath::dir(&format!("cw-{name}"));
    for n in nodes {
        fs::write(t.join(n), "").unwrap();
    }
    t
}
