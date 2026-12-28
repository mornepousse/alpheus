//! The history's save beside a link planted where its temporary file goes, and the mode it gives.

use super::{History, history_path};
use alpheus_common::temp_path::TempPath;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

#[test]
fn a_link_planted_at_the_temporary_name_is_not_followed() {
    let dir = TempPath::dir("history-planted");
    let (path, victim) = (history_path(&dir), dir.join("victim"));
    fs::write(&victim, "mine").unwrap();
    let pid = std::process::id();
    for tmp in [format!("launcher-history.tmp-{pid}"), format!(".launcher-history.tmp-{pid}")] {
        symlink(&victim, dir.join(tmp)).unwrap();
    }
    let mut history = History::empty(200);
    history.record("app:a", 1);
    history.save(&path).unwrap();
    assert_eq!(fs::read_to_string(&victim).unwrap(), "mine");
    assert_eq!(fs::read_to_string(&path).unwrap(), history.to_text());
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_save_removes_the_temporary_file_of_a_dead_process() {
    let dir = TempPath::dir("history-dead");
    // pid_max is at most 2^22, so pid 999999999 never runs.
    let left = dir.join(".launcher-history.tmp-999999999");
    fs::write(&left, "").unwrap();
    History::empty(200).save(&history_path(&dir)).unwrap();
    assert!(!left.exists());
}
