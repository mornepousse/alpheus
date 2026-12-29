//! The tests of `processes/rows.rs`.

use super::testing::*;
use crate::processes::excluded::Excluded;
use crate::processes::proc_row::ProcRow;
use crate::processes::rows::rows;
use crate::processes::snapshot::{MAX_PROCESSES, clock_ticks_per_second, snapshot};

fn names(rows: &[ProcRow]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

#[test]
fn pid_1_alpheus_and_the_session_leader_are_never_offered() {
    let root = tree("proc-excluded");
    for (pid, comm) in [(1, "init"), (200, "alpheus-demon"), (300, "leader"), (400, "editor")] {
        write(&root, &Fake::new(pid, comm));
    }
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    let excluded = Excluded { pids: vec![200, 300], comms: Vec::new() };
    assert_eq!(names(&rows(None, &samples, &excluded)), ["editor"]);
    // PID 1 stays out even when nobody listed it.
    assert!(!rows(None, &samples, &none()).iter().any(|r| r.pid == 1));
}

#[test]
fn the_compositor_and_the_user_manager_are_never_offered_by_name() {
    let root = tree("proc-comms");
    for (pid, comm) in [(200, "sway"), (201, "systemd"), (202, "editor")] {
        write(&root, &Fake::new(pid, comm));
    }
    let samples = snapshot(&root, ME, MAX_PROCESSES);
    let excluded = Excluded { pids: Vec::new(), comms: vec!["sway".into(), "systemd".into()] };
    assert_eq!(names(&rows(None, &samples, &excluded)), ["editor"]);
}

#[test]
fn rows_sort_by_rss_then_by_cpu_once_sampled() {
    let root = tree("proc-sort");
    write(&root, &Fake { pages: 300, ..Fake::new(200, "big") });
    write(&root, &Fake { pages: 200, ..Fake::new(201, "busy") });
    write(&root, &Fake { pages: 100, ..Fake::new(202, "small") });
    let first = snapshot(&root, ME, MAX_PROCESSES);
    let unsampled = rows(None, &first, &none());
    assert_eq!(names(&unsampled), ["big", "busy", "small"]);
    assert!(unsampled.iter().all(|r| r.cpu_pct.is_none()), "no CPU figure before a second sample");

    // One second later: `busy` used half a core, `small` a tenth.
    let tick = clock_ticks_per_second();
    write_uptime(&root, 10_100);
    write(&root, &Fake { pages: 300, ..Fake::new(200, "big") });
    write(&root, &Fake { pages: 200, ticks: tick / 2, ..Fake::new(201, "busy") });
    write(&root, &Fake { pages: 100, ticks: tick / 10, ..Fake::new(202, "small") });
    let second = snapshot(&root, ME, MAX_PROCESSES);
    let sampled = rows(Some(&first), &second, &none());
    assert_eq!(names(&sampled), ["busy", "small", "big"]);
    let busy = sampled[0].cpu_pct.unwrap();
    assert!((busy - 50.0).abs() < 1.0, "half a core in one second, got {busy}");
    assert_eq!(sampled[2].cpu_pct, Some(0.0), "an idle process shows 0, not nothing");
}

#[test]
fn a_reused_pid_does_not_inherit_the_cpu_of_the_process_that_had_it() {
    let root = tree("proc-reuse-cpu");
    write(&root, &Fake { ticks: 10, start: 500, ..Fake::new(200, "old") });
    let first = snapshot(&root, ME, MAX_PROCESSES);
    write_uptime(&root, 10_100);
    // The same pid, another start time, more time used than the old one had: a new process, idle for the list.
    write(&root, &Fake { ticks: 5_000, start: 900, ..Fake::new(200, "new") });
    let second = snapshot(&root, ME, MAX_PROCESSES);
    let sampled = rows(Some(&first), &second, &none());
    assert_eq!(sampled[0].cpu_pct, Some(0.0), "a new start time is a new process");
}
