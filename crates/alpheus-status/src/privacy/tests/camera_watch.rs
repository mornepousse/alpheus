//! Tests of the inotify watch on a temporary directory of plain files.

use crate::privacy::camera::camera_watch::CameraWatch;
use crate::privacy::camera::camera_watch::MAX_DEVICE_WATCHES;
use crate::privacy::tests::camera_support::dev;
use crate::privacy::tests::camera_support::euid;
use std::fs;

#[test]
fn an_open_and_a_close_of_a_node_are_triggers() {
    let t = dev("open", &["video0"]);
    let mut w = CameraWatch::start(&t).unwrap();
    assert_eq!(w.watched(), 1);
    drop(fs::File::open(t.join("video0")).unwrap());
    assert!(w.drain());
    assert!(!w.drain());
}

/// Of the names present at start, only the `video*` ones are watched.
#[test]
fn only_video_nodes_present_at_start_are_watched() {
    let t = dev("start", &["snd0", "video0"]);
    let w = CameraWatch::start(&t).unwrap();
    assert_eq!(w.watched(), 1);
}

#[test]
fn a_node_appearing_is_watched_then_triggers() {
    let t = dev("appear", &[]);
    let mut w = CameraWatch::start(&t).unwrap();
    assert_eq!(w.watched(), 0);
    fs::write(t.join("video1"), "").unwrap();
    assert!(w.drain());
    assert_eq!(w.watched(), 1);
    drop(fs::File::open(t.join("video1")).unwrap());
    assert!(w.drain());
}

#[test]
fn a_refused_node_is_retried_on_its_attrib() {
    use std::os::unix::fs::PermissionsExt;
    if euid() == 0 {
        eprintln!("skipped: root can watch a mode 000 node");
        return;
    }
    let t = dev("refused", &[]);
    fs::write(t.join("video2"), "").unwrap();
    fs::set_permissions(t.join("video2"), fs::Permissions::from_mode(0o000)).unwrap();
    let mut w = CameraWatch::start(&t).unwrap();
    assert_eq!(w.watched(), 0);
    fs::set_permissions(t.join("video2"), fs::Permissions::from_mode(0o644)).unwrap();
    assert!(w.drain());
    assert_eq!(w.watched(), 1);
    drop(fs::File::open(t.join("video2")).unwrap());
    assert!(w.drain(), "a later open triggers");
}

#[test]
fn a_node_touched_again_is_not_counted_twice() {
    use std::os::unix::fs::PermissionsExt;
    let t = dev("twice", &["video0"]);
    let mut w = CameraWatch::start(&t).unwrap();
    fs::set_permissions(t.join("video0"), fs::Permissions::from_mode(0o600)).unwrap();
    assert!(w.drain());
    assert_eq!(w.watched(), 1);
}

#[test]
fn a_deleted_node_is_forgotten() {
    let t = dev("gone", &["video0"]);
    let mut w = CameraWatch::start(&t).unwrap();
    fs::remove_file(t.join("video0")).unwrap();
    assert!(w.drain());
    assert_eq!(w.watched(), 0);
    assert!(!w.drain(), "its IN_IGNORED is not a trigger");
}

#[test]
fn a_name_that_is_not_video_never_triggers() {
    let t = dev("other", &["video0"]);
    let mut w = CameraWatch::start(&t).unwrap();
    fs::write(t.join("snd0"), "").unwrap();
    assert!(!w.drain());
}

#[test]
fn no_more_than_the_watch_limit_of_nodes_are_watched() {
    let names: Vec<String> = (0..65).map(|i| format!("video{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let t = dev("limit", &refs);
    let mut w = CameraWatch::start(&t).unwrap();
    assert_eq!(w.watched(), MAX_DEVICE_WATCHES);
    // An attrib on an unwatched one past the limit changes nothing.
    for n in &names {
        let _ = fs::set_permissions(t.join(n), <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o600));
    }
    w.drain();
    assert_eq!(w.watched(), MAX_DEVICE_WATCHES);
}

#[test]
fn a_dev_dir_that_does_not_exist_cannot_be_watched() {
    let t = dev("missing", &[]);
    let err = CameraWatch::start(&t.join("nope")).err().unwrap();
    assert_eq!(err, "cannot watch the device directory (not found)", "a kind word, never the path");
}

#[test]
fn a_watched_node_at_the_limit_keeps_its_watch_on_attrib() {
    use std::os::unix::fs::PermissionsExt;
    let names: Vec<String> = (0..MAX_DEVICE_WATCHES).map(|i| format!("video{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let t = dev("limit-attrib", &refs);
    let mut w = CameraWatch::start(&t).unwrap();
    assert_eq!(w.watched(), MAX_DEVICE_WATCHES);
    fs::set_permissions(t.join("video7"), fs::Permissions::from_mode(0o600)).unwrap();
    assert!(w.drain());
    assert_eq!(w.watched(), MAX_DEVICE_WATCHES);
    drop(fs::File::open(t.join("video7")).unwrap());
    assert!(w.drain(), "its kernel watch survived the attrib");
}
