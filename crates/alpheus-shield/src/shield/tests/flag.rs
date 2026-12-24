//! Tests of the flag file's reading.

use crate::shield::state::flag::read_flag;
use alpheus_common::temp_path::TempPath;

#[test]
fn read_flag_tells_missing_from_unreadable() {
    let d = TempPath::dir("shield-flag");
    let flag = d.as_ref().join("on");
    assert_eq!(read_flag(&flag), Some(false));
    std::fs::write(&flag, "").unwrap();
    assert_eq!(read_flag(&flag), Some(true));
    // A parent that is a plain file: the answer is an error, not "off".
    let plain = d.as_ref().join("plain");
    std::fs::write(&plain, "").unwrap();
    assert_eq!(read_flag(&plain.join("on")), None);
}

#[test]
fn a_directory_at_the_flag_path_is_not_on() {
    let d = TempPath::dir("shield-flag-kinds");
    let d = d.as_ref();
    std::fs::create_dir(d.join("dir")).unwrap();
    assert_eq!(read_flag(&d.join("dir")), None, "a directory is neither on nor off");
    std::fs::write(d.join("file"), "").unwrap();
    std::os::unix::fs::symlink(d.join("file"), d.join("to-file")).unwrap();
    assert_eq!(read_flag(&d.join("to-file")), Some(true), "a link to a regular file counts");
    std::os::unix::fs::symlink(d.join("dir"), d.join("to-dir")).unwrap();
    assert_eq!(read_flag(&d.join("to-dir")), None);
    std::os::unix::fs::symlink(d.join("absent"), d.join("dangling")).unwrap();
    assert_eq!(read_flag(&d.join("dangling")), Some(false), "a dangling link is nothing there");
}
