//! The tests of `processes/signaller.rs`.

use super::testing::*;
use crate::processes::excluded::Excluded;
use crate::processes::sig::Sig;
use crate::processes::signal_error::SignalError;
use crate::processes::signaller::{Signaller, send};
use std::cell::RefCell;

/// A `Signaller` that records every signal and answers with a chosen start time and result.
struct Recording {
    start: Option<u64>,
    result: Result<(), SignalError>,
    sent: RefCell<Vec<(i32, Sig)>>,
}

impl Recording {
    fn new(start: Option<u64>) -> Recording {
        Recording { start, result: Ok(()), sent: RefCell::new(Vec::new()) }
    }
}

impl Signaller for Recording {
    fn signal(&self, pid: i32, sig: Sig) -> Result<(), SignalError> {
        self.sent.borrow_mut().push((pid, sig));
        self.result
    }

    fn start_time(&self, _pid: i32) -> Option<u64> {
        self.start
    }
}

#[test]
fn a_matching_start_time_sends_the_signal() {
    let fake = Recording::new(Some(500));
    assert_eq!(send(&fake, 200, 500, Sig::Term, &none()), Ok(()));
    assert_eq!(fake.sent.borrow().as_slice(), [(200, Sig::Term)]);
}

#[test]
fn a_reused_pid_is_never_signalled() {
    let fake = Recording::new(Some(900));
    assert_eq!(send(&fake, 200, 500, Sig::Kill, &none()), Err(SignalError::Reused));
    assert!(fake.sent.borrow().is_empty(), "nothing was sent to the new process");
}

#[test]
fn a_pid_that_is_gone_is_never_signalled() {
    let fake = Recording::new(None);
    assert_eq!(send(&fake, 200, 500, Sig::Term, &none()), Err(SignalError::Gone));
    assert!(fake.sent.borrow().is_empty());
}

#[test]
fn a_pid_that_could_reach_a_group_or_init_is_refused() {
    // kill(0), kill(-1) and kill(-pid) signal groups, never one program: refused before anything.
    let fake = Recording::new(Some(500));
    for pid in [i32::MIN, -200, -1, 0, 1] {
        assert_eq!(send(&fake, pid, 500, Sig::Kill, &none()), Err(SignalError::Other), "pid {pid}");
    }
    assert!(fake.sent.borrow().is_empty());
}

#[test]
fn an_excluded_pid_is_refused_even_when_asked_for() {
    let fake = Recording::new(Some(500));
    let excluded = Excluded { pids: vec![200], comms: Vec::new() };
    assert_eq!(send(&fake, 200, 500, Sig::Kill, &excluded), Err(SignalError::Denied));
    assert!(fake.sent.borrow().is_empty(), "nothing was sent to an excluded process");
    assert_eq!(send(&fake, 201, 500, Sig::Kill, &excluded), Ok(()), "another pid is not affected");
}

#[test]
fn the_signals_failure_is_passed_on() {
    let mut fake = Recording::new(Some(500));
    fake.result = Err(SignalError::Denied);
    assert_eq!(send(&fake, 200, 500, Sig::Term, &none()), Err(SignalError::Denied));
}
