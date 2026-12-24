//! Tests of the kill list's pure half (`processes.rs`): a synthetic `/proc` tree in a temporary
//! folder, the rows built from two samples, the search, and the signal that checks a pid's start
//! time first. Nothing here reads the real `/proc` or signals anything: the signal goes to a fake
//! that records what it was asked.

use super::testing::*;
use crate::processes::rows::rows;
use crate::processes::snapshot::{CMDLINE_MAX, MAX_PROCESSES, ancestors, page_kb, snapshot};
use std::fs;

#[test]
fn only_the_users_processes_are_listed() {
    let root = tree("proc-uid");
    write(&root, &Fake::new(200, "mine"));
    write(&root, &Fake { uid: 0, ..Fake::new(201, "theirs") });
    write(&root, &Fake { uid: 1001, ..Fake::new(202, "other-user") });
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    assert_eq!(rows(None, &samples, &none()).iter().map(|r| r.pid).collect::<Vec<_>>(), [200]);
}

#[test]
fn a_comm_with_spaces_and_parentheses_still_parses() {
    let root = tree("proc-comm");
    write(&root, &Fake { ticks: 7, start: 42, ..Fake::new(300, "a b) (c") });
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    assert_eq!(samples.len(), 1);
    assert_eq!((samples[0].name.as_str(), samples[0].ticks, samples[0].start), ("a b) (c", 7, 42));
}

#[test]
fn a_process_that_vanishes_mid_read_is_skipped() {
    let root = tree("proc-vanish");
    write(&root, &Fake::new(400, "stays"));
    // A directory with no files at all, and one with a stat that is not one.
    fs::create_dir_all(root.join("401")).unwrap();
    fs::create_dir_all(root.join("402")).unwrap();
    fs::write(root.join("402/stat"), "garbage").unwrap();
    fs::write(root.join("402/status"), "Uid:\t1000\t1000\t1000\t1000\n").unwrap();
    // Not a process at all.
    fs::create_dir_all(root.join("sys")).unwrap();
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    assert_eq!(samples.iter().map(|s| s.pid).collect::<Vec<_>>(), [400]);
}

#[test]
fn at_most_max_processes_are_read() {
    let root = tree("proc-max");
    for pid in 500..510 {
        write(&root, &Fake::new(pid, "many"));
    }
    assert_eq!(snapshot(&root, ME, 4).len(), 4);
    assert_eq!(MAX_PROCESSES, 4096, "the bound the plan states");
}

#[test]
fn the_memory_is_the_resident_pages_in_kilobytes() {
    let root = tree("proc-rss");
    write(&root, &Fake { pages: 250, ..Fake::new(600, "big") });
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    assert_eq!(samples[0].rss_kb, 250 * page_kb());
}

#[test]
fn the_command_line_is_joined_capped_and_cleaned() {
    let root = tree("proc-cmdline");
    write(&root, &Fake { cmdline: b"/bin/prog\0--flag\0va\x1b[31lue\0", ..Fake::new(700, "prog") });
    let long = vec![b'x'; 2000];
    write(&root, &Fake { cmdline: &long, ..Fake::new(701, "long") });
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    let by = |pid| samples.iter().find(|s| s.pid == pid).unwrap();
    assert_eq!(by(700).cmdline, "/bin/prog --flag va[31lue", "NULs become spaces, the escape byte is dropped");
    assert_eq!(by(701).cmdline.len(), CMDLINE_MAX);
}

#[test]
fn a_process_name_is_cleaned_of_control_characters_like_the_command_line() {
    let root = tree("proc-name-clean");
    // prctl(PR_SET_NAME) can put an escape sequence or a newline in a name.
    write(&root, &Fake::new(800, "bad\u{1b}[31mname\nline"));
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    assert_eq!(samples[0].name, "bad[31mnameline");
}

#[test]
fn the_ancestors_are_walked_up_to_init_whoever_owns_them() {
    let root = tree("proc-ancestors");
    // 10 (the maintainer's launcher script) <- 15 (another user's wrapper) <- 20 (the compositor).
    write(&root, &Fake { ppid: 1, ..Fake::new(10, "bash") });
    write(&root, &Fake { ppid: 10, uid: 0, ..Fake::new(15, "wrapper") });
    write(&root, &Fake { ppid: 15, ..Fake::new(20, "mango") });
    assert_eq!(ancestors(&root, 20), [15, 10]);
    assert_eq!(ancestors(&root, 10), Vec::<i32>::new(), "init's child has none");
    assert_eq!(ancestors(&root, 999), Vec::<i32>::new(), "an unknown pid has none");
}

#[test]
fn the_ancestor_walk_ends_on_a_loop_or_a_missing_parent() {
    let root = tree("proc-ancestors-loop");
    write(&root, &Fake { ppid: 31, ..Fake::new(30, "a") });
    write(&root, &Fake { ppid: 30, ..Fake::new(31, "b") });
    assert_eq!(ancestors(&root, 30), [31]);
    write(&root, &Fake { ppid: 77, ..Fake::new(40, "orphan") });
    assert_eq!(ancestors(&root, 40), [77], "the missing parent is itself listed, the walk stops there");
}
