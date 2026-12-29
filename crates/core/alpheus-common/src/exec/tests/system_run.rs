//! `run` on a real executor: how it waits and what it reads (pidfd and pipes, no polling).

use crate::exec::error::ExecError;
use crate::exec::executor::Executor;
use crate::exec::system::SystemExecutor;
use std::sync::Arc;
use std::time::{Duration, Instant};

// Only `sh`, `sleep` and `head` are launched here: no session tool.
fn exec() -> SystemExecutor {
    SystemExecutor::new(Duration::from_secs(5))
}

#[test]
fn output_bigger_than_the_pipes_does_not_deadlock() {
    let script = r#"head -c 2000000 /dev/zero | tr '\0' a; head -c 2000000 /dev/zero | tr '\0' b >&2; exit 2"#;
    let out = exec().run("sh", &["-c", script]).unwrap();
    assert_eq!(out.code, Some(2));
    assert_eq!(out.stdout.len(), 2_000_000);
    assert_eq!(out.stderr.len(), 2_000_000);
    assert!(out.stdout.bytes().all(|b| b == b'a') && out.stderr.bytes().all(|b| b == b'b'));
}

#[test]
fn output_is_lossy_utf8() {
    let out = exec().run("sh", &["-c", r"printf 'a\377b'; printf '\377' >&2"]).unwrap();
    assert_eq!(out.stdout, "a\u{fffd}b");
    assert_eq!(out.stderr, "\u{fffd}");
}

/// A wait is a wait, not a loop of sleeps: with a pidfd a 300 ms command costs a handful of
/// poll(2) calls; without one the 5 ms slices make dozens (which proves the counter sees them).
#[test]
fn waiting_does_not_poll() {
    use crate::exec::system::POLLS;
    let polls = |use_pidfd: bool| {
        POLLS.with(|p| p.set(0));
        let out = exec().run_inner("sleep", &["0.3"], Duration::from_secs(5), use_pidfd).unwrap();
        assert!(out.success());
        POLLS.with(std::cell::Cell::get)
    };
    let with_pidfd = polls(true);
    assert!(with_pidfd <= 3, "{with_pidfd} polls for one 300 ms command");
    let without = polls(false);
    assert!(without >= 10, "{without} polls without a pidfd: the counter does not see the slices");
}

#[test]
fn a_child_that_closes_its_pipes_but_runs_on_is_waited_for() {
    let t = Instant::now();
    let out = exec().run("sh", &["-c", "exec >&- 2>&-; sleep 0.3; exit 4"]).unwrap();
    assert_eq!(out.code, Some(4));
    assert!(t.elapsed() >= Duration::from_millis(250), "returned before the child ended");
    let e = SystemExecutor::new(Duration::from_millis(100));
    assert_eq!(e.run("sh", &["-c", "exec >&- 2>&-; sleep 5"]), Err(ExecError::Timeout));
}

/// A grandchild that keeps the pipes after the child's end does not hold `run` back: what the child
/// wrote is complete once it has ended.
#[test]
fn a_grandchild_holding_the_pipes_does_not_hold_run_back() {
    let t = Instant::now();
    let out = exec().run("sh", &["-c", "sleep 5 & echo $$ >&2; echo hi"]);
    let elapsed = t.elapsed();
    let pgid = out.as_ref().ok().and_then(|o| o.stderr.trim().parse::<libc::pid_t>().ok());
    if let Some(pgid) = pgid {
        // SAFETY: kill(2) on the group of the shell this test started, not reaped before.
        unsafe { libc::kill(-pgid, libc::SIGKILL) };
    }
    let out = out.unwrap();
    assert!(pgid.is_some(), "no pid in {:?}", out.stderr);
    assert_eq!(out.stdout, "hi\n");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
}

/// A grandchild that writes without end to the pipes after the child's end is not read to the end
/// either: what the pipes held when the child ended is all `run` takes, even on a short limit.
#[test]
fn a_chatty_grandchild_does_not_hold_run_back() {
    let e = SystemExecutor::new(Duration::from_secs(2));
    let t = Instant::now();
    // The shell is its group's leader: its pid, told on stderr, is the PGID `yes` runs in.
    let out = e.run("sh", &["-c", "yes & echo $$ >&2; echo hi"]);
    let elapsed = t.elapsed();
    let pgid = out.as_ref().ok().and_then(|o| o.stderr.trim().parse::<libc::pid_t>().ok());
    if let Some(pgid) = pgid {
        // SAFETY: kill(2) on the group of the shell this test started, not reaped before.
        unsafe { libc::kill(-pgid, libc::SIGKILL) };
    }
    let out = out.unwrap();
    assert!(pgid.is_some(), "no pid in {:?}", out.stderr);
    assert!(out.stdout.contains("hi\n"), "the child's own output is read");
    assert!(out.stdout.len() < 8 << 20, "{} bytes read from a grandchild", out.stdout.len());
    assert!(elapsed < Duration::from_millis(1500), "{elapsed:?}");
}

/// Without a pidfd (kernel before 5.3) the same runs, by short waits on the pipes.
#[test]
fn without_a_pidfd_the_same_results() {
    let e = exec();
    let out = e.run_inner("sh", &["-c", "echo oops >&2; printf out; exit 3"], Duration::from_secs(5), false).unwrap();
    assert_eq!((out.code, out.stdout.as_str(), out.stderr.as_str()), (Some(3), "out", "oops\n"));
    let big = e.run_inner("sh", &["-c", "head -c 1000000 /dev/zero | tr '\\0' a"], Duration::from_secs(5), false).unwrap();
    assert_eq!(big.stdout.len(), 1_000_000);
    assert_eq!(e.run_inner("sleep", &["5"], Duration::from_millis(100), false), Err(ExecError::Timeout));
}

#[test]
fn kill_running_ends_a_run_that_is_writing() {
    let e = Arc::new(SystemExecutor::new(Duration::from_secs(30)));
    let e2 = e.clone();
    let h = std::thread::spawn(move || e2.run("sh", &["-c", "while :; do echo x; sleep 0.01; done"]));
    let t = Instant::now();
    while e.running.lock().unwrap().pids.is_empty() {
        assert!(t.elapsed() < Duration::from_secs(2), "the command did not start");
        std::thread::sleep(Duration::from_millis(5));
    }
    e.kill_running();
    let out = h.join().unwrap().unwrap();
    assert_eq!(out.code, None);
    assert!(t.elapsed() < Duration::from_secs(2));
}

/// What a child wrote just before it ended is all there, however it raced with the wait's end.
#[test]
fn output_written_just_before_the_end_is_all_read() {
    let e = exec();
    for _ in 0..30 {
        let out = e.run("sh", &["-c", "head -c 60000 /dev/zero >&2; head -c 60000 /dev/zero | tr '\\0' a"]).unwrap();
        assert_eq!((out.stdout.len(), out.stderr.len()), (60000, 60000));
    }
}
