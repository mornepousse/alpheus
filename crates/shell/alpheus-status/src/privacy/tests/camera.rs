//! Tests of the camera files' pure parts (`camera.rs`): the scan over fake `/proc` and `/dev`
//! trees, the record filter, and the inotify watch on a temporary directory of plain files.

use crate::privacy::camera::SCAN_DEBOUNCE;
use crate::privacy::camera::SCAN_MAX_WAIT;
use crate::privacy::camera::scan;
use crate::privacy::camera::scan_bounded;
use crate::privacy::camera::scan_deadline;
use crate::privacy::tests::camera_support::SELF_PID;
use crate::privacy::tests::camera_support::euid;
use crate::privacy::tests::camera_support::proc_with;
use crate::privacy::tests::camera_support::scan_of;
use crate::privacy::tests::camera_support::tree;
use std::fs;
use std::os::unix::fs::symlink;
use std::time::Duration;
use std::time::Instant;

/// A trigger every 200 ms keeps pushing the debounce back; the scan still runs by the first
/// trigger + 1 s, and a lone trigger keeps the plain debounce.
#[test]
fn a_steady_stream_of_triggers_is_scanned_within_the_max_wait() {
    let first = Instant::now();
    assert_eq!(scan_deadline(first, first), first + SCAN_DEBOUNCE);
    let mut scanned = None;
    for i in 0..=10u32 {
        let now = first + Duration::from_millis(200) * i;
        let deadline = scan_deadline(first, now);
        if deadline <= now + Duration::from_millis(200) {
            scanned = Some(deadline);
            break;
        }
    }
    assert_eq!(scanned, Some(first + SCAN_MAX_WAIT));
}

#[test]
fn a_holder_is_named_by_its_comm() {
    let t = tree("named");
    proc_with(&t, 4242, Some("fakecam\n"), &t.join("dev/video0"));
    let s = scan_of(&t);
    assert_eq!(s.camera.names, vec!["fakecam".to_string()]);
    assert!(!s.camera.unnamed && !s.bounded);
}

#[test]
fn two_processes_with_one_name_give_one_name() {
    let t = tree("two");
    proc_with(&t, 10, Some("fakecam\n"), &t.join("dev/video0"));
    proc_with(&t, 11, Some("fakecam\n"), &t.join("dev/video0"));
    assert_eq!(scan_of(&t).camera.names, vec!["fakecam".to_string()]);
}

#[test]
fn pipewire_wireplumber_and_the_daemon_itself_are_not_holders() {
    let t = tree("drop");
    proc_with(&t, 20, Some("pipewire\n"), &t.join("dev/video0"));
    proc_with(&t, 21, Some("wireplumber\n"), &t.join("dev/video0"));
    proc_with(&t, SELF_PID, Some("alpheus-demon\n"), &t.join("dev/video0"));
    assert!(!scan_of(&t).camera.active());
}

#[test]
fn a_link_that_is_not_a_video_node_directly_in_dev_dir_is_ignored() {
    let t = tree("other");
    let d = t.join("proc/30");
    fs::create_dir_all(d.join("fd")).unwrap();
    fs::write(d.join("comm"), "recorder\n").unwrap();
    symlink(t.join("dev/snd0"), d.join("fd/3")).unwrap();
    symlink("/elsewhere/video0", d.join("fd/4")).unwrap();
    symlink("socket:[1]", d.join("fd/5")).unwrap();
    symlink(t.join("dev/sub/video0"), d.join("fd/6")).unwrap();
    assert!(!scan_of(&t).camera.active());
}

#[test]
fn a_process_of_another_user_is_skipped() {
    let t = tree("uid");
    proc_with(&t, 40, Some("fakecam\n"), &t.join("dev/video0"));
    let s = scan(&t.join("proc"), &t.join("dev"), euid() + 1, SELF_PID);
    assert!(!s.camera.active());
    assert!(!s.bounded);
}

#[test]
fn entries_that_are_gone_or_unreadable_are_skipped_and_a_nameless_holder_is_unnamed() {
    let t = tree("vanish");
    fs::create_dir_all(t.join("proc/50")).unwrap(); // no fd dir
    fs::create_dir_all(t.join("proc/self")).unwrap(); // not a pid
    proc_with(&t, 51, Some("recorder\n"), &t.join("dev/video0"));
    proc_with(&t, 52, None, &t.join("dev/video0")); // comm gone
    proc_with(&t, 53, Some("\u{200b}\n"), &t.join("dev/video0")); // cleans to empty
    let s = scan_of(&t);
    assert_eq!(s.camera.names, vec!["recorder".to_string()]);
    assert!(s.camera.unnamed);
    let none = scan(&t.join("missing"), &t.join("dev"), euid(), SELF_PID);
    assert!(!none.camera.active() && !none.bounded);
}

/// A link whose target has no file name (the root, say) is skipped, and the descriptors after it
/// are still looked at. The order in which `read_dir` lists the descriptors is not guaranteed and
/// the scan does not sort it, so with twelve such links and one video link the video one is
/// likely, not certainly, read after some of them.
#[test]
fn a_link_with_no_file_name_does_not_stop_the_listing() {
    let t = tree("nofile");
    let d = t.join("proc/80");
    fs::create_dir_all(d.join("fd")).unwrap();
    fs::write(d.join("comm"), "fakecam\n").unwrap();
    for n in 0..12 {
        symlink("/", d.join(format!("fd/{n}"))).unwrap();
    }
    symlink(t.join("dev/video0"), d.join("fd/12")).unwrap();
    assert_eq!(scan_of(&t).camera.names, vec!["fakecam".to_string()]);
}

/// A directory of `proc_dir` that is not a number is not a process, even if it holds a video node.
#[test]
fn a_directory_that_is_not_a_number_is_not_a_process() {
    let t = tree("notpid");
    let d = t.join("proc/not-a-pid");
    fs::create_dir_all(d.join("fd")).unwrap();
    fs::write(d.join("comm"), "fakecam\n").unwrap();
    symlink(t.join("dev/video0"), d.join("fd/3")).unwrap();
    assert!(!scan_of(&t).camera.active());
}

#[test]
fn the_process_bound_marks_the_scan_as_cut() {
    let t = tree("pids");
    for pid in [60, 61, 62] {
        proc_with(&t, pid, Some("fakecam\n"), &t.join("dev/video0"));
    }
    assert!(scan_bounded(&t.join("proc"), &t.join("dev"), euid(), SELF_PID, 2, 8, 1000).bounded);
    assert!(!scan_bounded(&t.join("proc"), &t.join("dev"), euid(), SELF_PID, 3, 8, 1000).bounded);
}

#[test]
fn the_descriptor_bound_marks_the_scan_as_cut() {
    let t = tree("fds");
    let d = t.join("proc/70");
    fs::create_dir_all(d.join("fd")).unwrap();
    fs::write(d.join("comm"), "fakecam\n").unwrap();
    for n in 0..3 {
        symlink("socket:[1]", d.join(format!("fd/{n}"))).unwrap();
    }
    assert!(scan_bounded(&t.join("proc"), &t.join("dev"), euid(), SELF_PID, 8, 2, 1000).bounded);
    assert!(!scan_bounded(&t.join("proc"), &t.join("dev"), euid(), SELF_PID, 8, 3, 1000).bounded);
}

/// Many processes each under the per-process bound still cost one readlink per descriptor: the
/// scan reads at most `max_total` of them, whatever the number of processes, and says it was cut.
#[test]
fn the_total_bound_cuts_many_processes_each_within_the_per_process_bound() {
    let t = tree("total");
    for pid in 100..110 {
        let d = t.join(format!("proc/{pid}"));
        fs::create_dir_all(d.join("fd")).unwrap();
        fs::write(d.join("comm"), "fakecam\n").unwrap();
        for n in 0..4 {
            symlink("socket:[1]", d.join(format!("fd/{n}"))).unwrap();
        }
    }
    let run = |total| scan_bounded(&t.join("proc"), &t.join("dev"), euid(), SELF_PID, 100, 100, total);
    assert!(run(39).bounded);
    assert!(!run(40).bounded);
    assert!(run(1).bounded);
}
