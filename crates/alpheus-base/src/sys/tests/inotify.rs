//! Tests of the inotify wrapper, on a real instance.

use crate::sys::inotify::Inotify;
use crate::sys::inotify::events::Events;
use alpheus_common::temp_path::TempPath;
use std::io;

fn names(i: &Inotify) -> Vec<(i32, u32, Vec<u8>)> {
    let mut seen = Vec::new();
    i.drain(|chunk| seen.extend(Events(chunk).map(|e| (e.wd, e.mask, e.name.to_vec()))));
    seen
}

#[test]
fn a_watch_reports_a_creation_and_drain_stops_when_the_queue_is_empty() {
    let dir = TempPath::dir("inotify-wrapper");
    let i = Inotify::new().unwrap();
    let wd = i.add(dir.as_ref(), libc::IN_CREATE).unwrap();
    assert!(names(&i).is_empty(), "nothing yet: drain returns, it does not block");
    std::fs::write(dir.as_ref().join("a"), b"").unwrap();
    assert_eq!(names(&i), vec![(wd, libc::IN_CREATE, b"a".to_vec())]);
    assert!(names(&i).is_empty(), "read once, gone");
}

#[test]
fn a_removed_watch_reports_nothing_more_and_a_missing_path_is_an_error() {
    let dir = TempPath::dir("inotify-wrapper-rm");
    let i = Inotify::new().unwrap();
    let wd = i.add(dir.as_ref(), libc::IN_CREATE).unwrap();
    i.rm(wd);
    names(&i);
    std::fs::write(dir.as_ref().join("b"), b"").unwrap();
    assert!(names(&i).is_empty(), "the watch is gone");
    let missing = i.add(&dir.as_ref().join("nowhere"), libc::IN_CREATE).unwrap_err();
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
}
