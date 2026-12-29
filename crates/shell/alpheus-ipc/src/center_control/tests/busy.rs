//! Tests of the busy lock: one holder, seen by the daemon's question, in an owner-only directory.

use super::server::TOKEN;
use crate::center_control::busy::*;
use alpheus_common::temp_path::TempPath;
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_held_busy_is_seen_and_freed_on_drop() {
    let dir = TempPath::dir("cc-busy");
    assert!(!is_busy(&dir, TOKEN), "no file is not busy");
    let busy = Busy::hold(&dir, TOKEN).unwrap();
    assert!(is_busy(&dir, TOKEN));
    assert!(Busy::hold(&dir, TOKEN).is_err(), "one holder");
    drop(busy);
    assert!(!is_busy(&dir, TOKEN));
}

#[test]
fn hold_keeps_the_directory_owner_only() {
    let dir = TempPath::new("cc-hold-mode");
    fs::create_dir_all(&*dir).unwrap();
    fs::set_permissions(&*dir, fs::Permissions::from_mode(0o755)).unwrap();
    let _busy = Busy::hold(&dir, TOKEN).unwrap();
    assert_eq!(fs::metadata(&*dir).unwrap().permissions().mode() & 0o777, 0o700);
}
