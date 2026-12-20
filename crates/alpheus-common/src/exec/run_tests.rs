//! `run` on a real executor: how it waits and what it reads (pidfd and pipes, no polling).

use super::*;

// Only `sh`, `sleep` and `head` are launched here: no session tool.
fn exec() -> SystemExecutor {
    SystemExecutor::new(Duration::from_secs(5))
}

/// Voluntary context switches of the calling thread: each sleep or blocking wait counts one.
fn voluntary_switches() -> u64 {
    let status = std::fs::read_to_string("/proc/thread-self/status").expect("proc status");
    let line = status.lines().find(|l| l.starts_with("voluntary_ctxt_switches:")).expect("counter");
    line.split_whitespace().nth(1).and_then(|n| n.parse().ok()).expect("number")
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

/// A wait is a wait, not a loop of sleeps: a 300 ms command costs the calling thread hardly more
/// wake-ups than a command that ends at once (a 5 ms polling would add about 60). Spawning has its
/// own, which depend on what else the process does, hence the comparison.
#[test]
fn waiting_does_not_poll() {
    let wakeups = |prog: &str, args: &[&str]| {
        let before = voluntary_switches();
        assert!(exec().run(prog, args).unwrap().success());
        voluntary_switches() - before
    };
    let at_once = (0..5).map(|_| wakeups("true", &[])).min().unwrap();
    let waited = wakeups("sleep", &["0.3"]);
    assert!(waited <= at_once + 10, "{waited} wake-ups for one 300 ms command, {at_once} for a command ending at once");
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
    let out = exec().run("sh", &["-c", "sleep 3 & echo hi"]).unwrap();
    assert_eq!(out.stdout, "hi\n");
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
}

/// A grandchild that writes without end to the pipes after the child's end is not read to the end
/// either: what the pipes held when the child ended is all `run` takes, even on a short limit.
#[test]
fn a_chatty_grandchild_does_not_hold_run_back() {
    let e = SystemExecutor::new(Duration::from_millis(200));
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
    assert!(elapsed < Duration::from_millis(150), "{elapsed:?}");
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
