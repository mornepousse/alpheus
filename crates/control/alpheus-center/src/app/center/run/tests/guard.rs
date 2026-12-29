//! The guard thread: asleep in the kernel until a stop signal, which raises the stop flag and, when
//! the loop does not end, forces the exit.

use super::super::{TOOL_TIMEOUT, block_guarded, guard, spawn_guard};
use alpheus_common::exec::system::SystemExecutor;
use std::os::unix::thread::JoinHandleExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// How many times thread `tid` of this process has gone to sleep and been woken.
fn wakes(tid: libc::pid_t) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/self/task/{tid}/status")).unwrap();
    let line = status.lines().find_map(|l| l.strip_prefix("voluntary_ctxt_switches:")).unwrap();
    line.trim().parse().unwrap()
}

/// Runs the guard in a thread, checks it stays asleep, sends it `signal` and returns what it
/// forced, and whether it raised the stop flag. `ends` is whether the loop has already ended.
fn signalled(signal: libc::c_int, ends: bool) -> (Option<libc::c_int>, bool) {
    let stop = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(ends));
    let (tid_tx, tid_rx) = mpsc::channel();
    let (s, d) = (stop.clone(), done);
    let guarded = thread::spawn(move || {
        let signals = block_guarded().unwrap();
        // SAFETY: gettid(2) takes nothing and cannot fail.
        tid_tx.send(unsafe { libc::gettid() }).unwrap();
        let mut forced = None;
        guard(&signals, &s, &d, |sig| forced = Some(sig));
        forced
    });
    let tid = tid_rx.recv().unwrap();
    thread::sleep(Duration::from_millis(100));
    let before = wakes(tid);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(wakes(tid), before, "the guard woke with no signal");
    assert!(!stop.load(Ordering::SeqCst));
    // SAFETY: a thread not yet joined, which has `signal` blocked: it stays pending for its sigwait.
    assert_eq!(unsafe { libc::pthread_kill(guarded.as_pthread_t(), signal) }, 0);
    let forced = guarded.join().unwrap();
    (forced, stop.load(Ordering::SeqCst))
}

#[test]
fn a_stop_signal_forces_the_exit_of_a_stuck_loop() {
    for signal in [libc::SIGTERM, libc::SIGHUP] {
        assert_eq!(signalled(signal, false), (Some(signal), true));
    }
}

#[test]
fn a_loop_that_ends_is_not_forced() {
    assert_eq!(signalled(libc::SIGTERM, true), (None, true));
}

/// What `run` starts: a thread of its own that, the loop not ending, exits with 128 + the signal.
#[test]
fn the_spawned_guard_exits_with_128_plus_the_signal() {
    for signal in [libc::SIGTERM, libc::SIGHUP] {
        let (code_tx, code_rx) = mpsc::channel();
        let guarded = thread::spawn(move || {
            // The guard's thread inherits this mask, as in `run`.
            let signals = block_guarded().unwrap();
            let exec = Arc::new(SystemExecutor::new(TOOL_TIMEOUT));
            spawn_guard(signals, exec, move |code| code_tx.send(code).unwrap())
        })
        .join()
        .unwrap();
        // SAFETY: a thread not yet joined, which has `signal` blocked: it stays pending for its sigwait.
        assert_eq!(unsafe { libc::pthread_kill(guarded.as_pthread_t(), signal) }, 0);
        assert_eq!(code_rx.recv_timeout(Duration::from_secs(5)), Ok(128 + signal));
        guarded.join().unwrap();
    }
}

/// SIGINT stays as it was: Ctrl+C in a foreground tool must reach the launcher's handler, not end
/// the control center through the guard.
#[test]
fn only_sigterm_and_sighup_are_blocked() {
    let blocked = thread::spawn(|| {
        block_guarded().unwrap();
        // SAFETY: an empty set and an out-parameter; SIG_BLOCK of an empty set changes nothing.
        unsafe {
            let (mut none, mut now): (libc::sigset_t, libc::sigset_t) = (std::mem::zeroed(), std::mem::zeroed());
            libc::sigemptyset(&mut none);
            libc::pthread_sigmask(libc::SIG_BLOCK, &none, &mut now);
            [libc::SIGTERM, libc::SIGHUP, libc::SIGINT].map(|s| libc::sigismember(&now, s) == 1)
        }
    })
    .join()
    .unwrap();
    assert_eq!(blocked, [true, true, false]);
}

/// A thread spawned before the mask is set would take the signal at its default action: the
/// program would die with the terminal left in raw mode.
#[test]
fn the_signals_are_blocked_before_any_thread() {
    let run = include_str!("../mod.rs").split_once("pub fn run(").expect("run").1;
    let at = |call: &str| run.find(call).unwrap_or_else(|| panic!("{call} is not in run"));
    assert!(at("block_guarded()?") < at("build_app("));
    assert!(at("block_guarded()?") < at("worker::spawn_with("));
}
