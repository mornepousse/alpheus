//! Tests of the raw system calls: the wait, the non-blocking flag, the disk.

use crate::sys::calls::*;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

extern "C" fn nothing(_: libc::c_int) {}

fn watching(s: &UnixStream) -> libc::pollfd {
    libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLIN, revents: 0 }
}

#[test]
fn set_nonblocking_makes_a_full_socket_return_would_block() {
    use std::io::Write;
    use std::os::fd::{AsFd, OwnedFd};
    let (a, _b) = UnixStream::pair().unwrap();
    let writer = OwnedFd::from(a);
    set_nonblocking(writer.as_fd()).unwrap();
    let mut file = std::fs::File::from(writer);
    let chunk = [0u8; 4096];
    // A blocking socket would stop here for good: a bounded loop ends in WouldBlock instead.
    let mut blocked = false;
    for _ in 0..100_000 {
        match file.write(&chunk) {
            Ok(n) => assert!(n > 0),
            Err(e) => {
                assert_eq!(e.kind(), io::ErrorKind::WouldBlock);
                blocked = true;
                break;
            }
        }
    }
    assert!(blocked);
}

#[test]
fn a_zero_timeout_only_looks() {
    let (a, b) = UnixStream::pair().unwrap();
    let mut fds = [watching(&a)];
    assert_eq!(poll(&mut fds, 0).unwrap(), 0, "nothing to read yet");
    io::Write::write_all(&mut &b, b"x").unwrap();
    assert_eq!(poll(&mut fds, 0).unwrap(), 1);
    assert_ne!(fds[0].revents & libc::POLLIN, 0, "the events are left in the slice");
}

/// A signal arriving during the wait does not end it: the call is retried until the data comes.
#[test]
fn an_interrupted_wait_is_retried() {
    // SAFETY: installs a handler that does nothing: the signal is no longer fatal, and poll(2) is
    // never restarted by a handler (signal(7)), so it returns EINTR.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = nothing as extern "C" fn(libc::c_int) as usize;
        assert_eq!(libc::sigaction(libc::SIGUSR1, &sa, std::ptr::null_mut()), 0);
    }
    let (a, b) = UnixStream::pair().unwrap();
    // SAFETY: pthread_self has no preconditions.
    let me = unsafe { libc::pthread_self() };
    let helper = std::thread::spawn(move || {
        // Signals every 20 ms for 300 ms: one lands while the thread is waiting, however late it
        // reaches poll on a loaded machine.
        for _ in 0..15 {
            std::thread::sleep(Duration::from_millis(20));
            // SAFETY: the waiting thread is alive until it has read the word written below.
            unsafe { libc::pthread_kill(me, libc::SIGUSR1) };
        }
        io::Write::write_all(&mut &b, b"x").unwrap();
    });
    let mut fds = [watching(&a)];
    assert_eq!(poll(&mut fds, 5000).unwrap(), 1, "the signal did not end the wait");
    helper.join().unwrap();
}

#[test]
fn statvfs_reads_a_real_filesystem_and_refuses_a_missing_path() {
    let fs = statvfs(&std::env::temp_dir()).expect("the temp dir's filesystem");
    assert!(fs.blocks > 0 && fs.free <= fs.blocks && fs.avail <= fs.free);
    assert_eq!(statvfs(Path::new("/nonexistent/alpheus")), None);
    assert_eq!(statvfs(Path::new("a\0b")), None);
}
