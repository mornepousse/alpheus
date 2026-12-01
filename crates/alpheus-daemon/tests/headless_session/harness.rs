//! Self-tests of the harness: they run without a compositor.

use super::*;

/// A wake-up is the loop blocking then running again: a voluntary switch. Involuntary ones are
/// preemptions under CPU load, not wake-ups: counting them made the budgets flaky.
#[test]
fn wakeups_count_voluntary_switches_only() {
    let status = "Name:\talpheus-demon\nvoluntary_ctxt_switches:\t12\nnonvoluntary_ctxt_switches:\t7\n";
    assert_eq!(common::switches(status), 12);
    assert_eq!(common::switches(""), 0);
}
/// A busy spin never blocks, so it makes no voluntary switch: the at-rest checks also read the CPU
/// time (utime + stime, fields 14 and 15 of a /proc stat line, after the command in parentheses,
/// which may hold spaces and parentheses itself).
#[test]
fn cpu_ticks_are_utime_plus_stime() {
    let stat = "4242 (alpheus (demon) x) S 1 4242 4242 0 -1 4194560 900 0 0 0 31 12 0 0 20 0 6 0 100 0";
    assert_eq!(common::cpu_ticks(stat), 43);
    assert_eq!(common::cpu_ticks(""), 0);
    assert_eq!(common::rest_ticks(Duration::from_secs(5)), common::REST_TICKS);
    assert_eq!(common::rest_ticks(Duration::from_secs(10)), 2 * common::REST_TICKS);
    assert_eq!(common::rest_ticks(Duration::from_secs(2)), common::REST_TICKS, "never below the 5 s allowance");
}
#[test]
fn a_ppm_is_read_pixel_by_pixel() {
    let ppm = Ppm::parse(b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06").unwrap();
    assert_eq!((ppm.width, ppm.height), (2, 1));
    assert_eq!((ppm.at(0, 0), ppm.at(1, 0), ppm.at(2, 0)), (Some([1, 2, 3]), Some([4, 5, 6]), None));
    assert!(Ppm::parse(b"P5\n2 1\n255\n\x01\x02").is_none(), "only binary RGB");
}
/// The `Fifo` fake prints the initial dump, then each array a test sends, in order, and
/// once killed nothing is left reading the pipe (it `exec`s its `cat`: the daemon's PDEATHSIG
/// reaches it).
#[test]
fn the_fifo_fake_pw_dump_prints_the_initial_dump_then_each_send() {
    // Declared first, so dropped last: removed after the child's group is gone, even on a failure.
    let tmp = TempDir::new("alpheus-it-pw-fifo");
    let dir = tmp.0.clone();
    let bin = fake_pw_dump_in(&dir, PwDump::Fifo);
    // Reaped with its whole group even when an assert below fails: a `cat` orphaned by a failure
    // would never exit, and would hold the caller's pipe (`cargo test | tail` hanging).
    let mut child = GroupChild::spawn(Command::new(bin.join("pw-dump")).stdout(Stdio::piped()));
    let mut out = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut buf = vec![0u8; 1 << 16];
        while let Ok(n) = out.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut seen = Vec::new();
    let mut read_until = |needle: &str| -> usize {
        let t = Instant::now();
        loop {
            if let Some(at) = String::from_utf8_lossy(&seen).find(needle) {
                return at;
            }
            assert!(t.elapsed() < DELAY, "the fake never printed {needle}");
            if let Ok(b) = rx.recv_timeout(Duration::from_millis(100)) {
                seen.extend(b);
            }
        }
    };
    read_until(r#""id":123,"#);
    let (first, second) = (volume_delta(AG06_SINK, 90, false), default_sink_delta(SPEAKER_SINK));
    pw_dump_send(&dir, &first);
    pw_dump_send(&dir, &second);
    let (a, b) = (read_until(&first), read_until(&second));
    assert!(a < b, "in the order sent");
    // The leader only, as the daemon's PDEATHSIG does: what this test proves is that nothing else
    // of the fake (no un-exec'd `cat`) is left reading the pipe. The guard's group kill comes after,
    // as cleanup (an empty group by then when the fake is right).
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(child.reaped(), "reaped by the test: the guard never signals its group again");
    use std::os::unix::fs::OpenOptionsExt;
    let left = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(dir.join("pw-dump.fifo"));
    assert_eq!(left.err().and_then(|e| e.raw_os_error()), Some(libc::ENXIO), "nothing reads the pipe once the fake is gone");
}
/// The harness's guards: a `GroupChild` the test reaped is never signalled
/// again (its pid may be reused); one never waited for is killed with its group and reaped on drop.
/// A `TempDir` is removed on drop.
#[test]
fn a_reaped_group_child_is_left_alone_and_a_temp_dir_goes_with_its_guard() {
    let tmp = TempDir::new("alpheus-it-guards");
    let dir = tmp.0.clone();
    let mut done = GroupChild::spawn(&mut Command::new("true"));
    assert!(!done.reaped());
    done.wait().unwrap();
    assert!(done.reaped(), "wait reaps");
    drop(done);
    let mut quick = GroupChild::spawn(&mut Command::new("true"));
    while quick.try_wait().unwrap().is_none() {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(quick.reaped(), "try_wait reaps once it exited");
    let mut left = GroupChild::spawn(Command::new("sleep").arg("30"));
    assert!(left.try_wait().unwrap().is_none() && !left.reaped());
    let pid = left.id() as i32;
    let t = Instant::now();
    drop(left);
    assert!(t.elapsed() < Duration::from_secs(5), "killed, not waited for: {:?}", t.elapsed());
    // SAFETY: signal 0 only checks that the pid exists; ours until reaped, reaped by the drop.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1, "killed and reaped by the guard");
    drop(tmp);
    assert!(!dir.exists(), "the temp dir went with its guard");
}
/// A send above PIPE_BUF would not be atomic: refused loudly, before the pipe is even opened.
#[test]
#[should_panic(expected = "PIPE_BUF")]
fn a_pw_dump_send_above_pipe_buf_fails_clearly() {
    pw_dump_send(Path::new("/nonexistent-alpheus-it"), &"x".repeat(4096));
}
