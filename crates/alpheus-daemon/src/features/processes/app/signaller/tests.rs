//! Tests of the real signaller: the errno words, the pidfd fallback, and that nothing unpinned is signalled.

use super::pidfd::{PidfdOpen, classify_pidfd_open, signal_error_of};
use super::{Pin, RealSignaller};
use alpheus_launcher_kit::processes;
use alpheus_launcher_kit::processes::excluded::Excluded;
use alpheus_launcher_kit::processes::sig::Sig;
use alpheus_launcher_kit::processes::signal_error::SignalError;
use alpheus_launcher_kit::processes::signaller::Signaller;
use std::path::PathBuf;

#[test]
fn errno_maps_to_the_two_words_and_the_rest() {
    assert_eq!(signal_error_of(libc::ESRCH), SignalError::Gone);
    assert_eq!(signal_error_of(libc::EPERM), SignalError::Denied);
    assert_eq!(signal_error_of(libc::EINVAL), SignalError::Other);
    assert_eq!(signal_error_of(0), SignalError::Other);
}

#[test]
fn the_real_signaller_reads_start_times_and_finds_a_missing_process_gone() {
    // A process of this test, found in the real /proc: its start time is a real, stable number.
    let signaller = RealSignaller::new(PathBuf::from("/proc"));
    let own = std::process::id() as i32;
    let first = signaller.start_time(own).expect("this process has a start time");
    assert_eq!(signaller.start_time(own), Some(first));
    // A pid that cannot exist is Gone: nothing is signalled, `send` never reaches `kill`.
    assert_eq!(signaller.start_time(i32::MAX), None);
    let nobody = Excluded { pids: Vec::new(), comms: Vec::new() };
    assert_eq!(processes::signaller::send(&signaller, i32::MAX, 1, Sig::Kill, &nobody), Err(SignalError::Gone));
    // A start time that is not ours: Reused, for this very process, and nothing is sent to it.
    assert_eq!(processes::signaller::send(&signaller, own, first + 1, Sig::Kill, &nobody), Err(SignalError::Reused));
}

#[test]
fn only_a_kernel_without_pidfd_falls_back_to_kill() {
    // ENOSYS: no pidfd_open on this kernel: the pid itself is the only way.
    assert!(matches!(classify_pidfd_open::<()>(Err(libc::ENOSYS)), PidfdOpen::Unsupported));
    // ESRCH: the process is gone.
    assert!(matches!(classify_pidfd_open::<()>(Err(libc::ESRCH)), PidfdOpen::Gone));
    // Anything else (no descriptors left, a permission): nothing may be sent by pid.
    for errno in [libc::EMFILE, libc::ENFILE, libc::EPERM, libc::EINVAL, libc::ENOMEM, 0] {
        assert!(matches!(classify_pidfd_open::<()>(Err(errno)), PidfdOpen::Failed), "errno {errno}");
    }
    assert!(matches!(classify_pidfd_open(Ok(7)), PidfdOpen::Pinned(7)));
}

#[test]
fn a_signal_without_a_pinned_process_sends_nothing() {
    // A pid that cannot exist: a stray kill(2) would answer Gone (ESRCH), so Other proves none was made.
    let signaller = RealSignaller::new(PathBuf::from("/proc"));
    assert_eq!(signaller.signal(i32::MAX, Sig::Kill), Err(SignalError::Other), "no start_time first, nothing sent");
    *signaller.pinned.borrow_mut() = Pin::Failed;
    assert_eq!(signaller.signal(i32::MAX, Sig::Kill), Err(SignalError::Other), "the pidfd could not be opened, nothing sent");
    *signaller.pinned.borrow_mut() = Pin::Fallback(1234);
    assert_eq!(signaller.signal(i32::MAX, Sig::Kill), Err(SignalError::Other), "a pin made for another pid is not this one's");
}

#[test]
fn a_pidfd_failure_other_than_enosys_is_not_a_start_time() {
    // start_time of a pid that is gone: ESRCH from pidfd_open, so Gone (None), never a fallback.
    let signaller = RealSignaller::new(PathBuf::from("/proc"));
    assert_eq!(signaller.start_time(i32::MAX), None);
    assert!(matches!(*signaller.pinned.borrow(), Pin::None));
}
