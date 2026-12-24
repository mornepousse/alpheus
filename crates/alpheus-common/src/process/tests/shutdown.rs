//! Tests of the stop signals and the watchdog.

use crate::process::shutdown::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const GRACE: Duration = Duration::from_millis(150);
const STEP: Duration = Duration::from_millis(5);

#[test]
fn watchdog_forces_exit_if_the_loop_is_stuck() {
    let (stop, done) = (AtomicBool::new(true), AtomicBool::new(false));
    let mut forced = false;
    let t = Instant::now();
    assert!(watch(&stop, &done, GRACE, STEP, || forced = true));
    assert!(forced, "stuck loop: exit forced");
    assert!(t.elapsed() >= GRACE, "only after the grace period ({:?})", t.elapsed());
}

#[test]
fn watchdog_lets_the_loop_exit_in_time() {
    let stop = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let (s2, d2) = (stop.clone(), done.clone());
    let h = std::thread::spawn(move || {
        let mut forced = false;
        let r = watch(&s2, &d2, GRACE, STEP, || forced = true);
        (r, forced)
    });
    // Longer than the grace period: without a signal, the watchdog counts nothing.
    std::thread::sleep(GRACE + Duration::from_millis(100));
    assert!(!h.is_finished(), "without a signal, the watchdog waits");
    stop.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(30));
    done.store(true, Ordering::SeqCst); // the loop exits within the delay
    assert_eq!(h.join().unwrap(), (false, false), "no forced exit");
}

/// Current disposition of signal `sig`.
fn handler(sig: libc::c_int) -> libc::sighandler_t {
    // SAFETY: read-only lookup of the disposition (new action null).
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        assert_eq!(libc::sigaction(sig, std::ptr::null(), &mut old), 0);
        old.sa_sigaction
    }
}

#[test]
fn sigterm_and_sighup_raise_the_flag() {
    install_signals().unwrap();
    let expected = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    for sig in [libc::SIGTERM, libc::SIGHUP] {
        // Checked BEFORE raise: without a handler, the signal would kill the tests.
        assert_eq!(handler(sig), expected, "signal {sig} without a handler");
        STOP_REQUESTED.store(false, Ordering::SeqCst);
        // SAFETY: raise(3) targets ourselves, handler installed above.
        assert_eq!(unsafe { libc::raise(sig) }, 0);
        assert!(STOP_REQUESTED.load(Ordering::SeqCst), "signal {sig}: flag not raised");
    }
    STOP_REQUESTED.store(false, Ordering::SeqCst);
    // SAFETY: restores the default disposition for the rest of the tests.
    unsafe {
        libc::signal(libc::SIGTERM, libc::SIG_DFL);
        libc::signal(libc::SIGHUP, libc::SIG_DFL);
    }
}

#[test]
fn blocked_signal_awaited_by_the_watchdog_thread() {
    let h = std::thread::spawn(|| {
        let set = block_signals().unwrap();
        // SAFETY: raise(3) targets THIS thread; the signal is blocked
        // there, it stays pending until sigwait (never delivered elsewhere).
        assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
        wait_signal(&set)
    });
    assert_eq!(h.join().unwrap(), libc::SIGTERM);
}
