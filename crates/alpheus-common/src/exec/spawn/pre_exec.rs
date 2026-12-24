//! What a child runs between fork and exec: signals unblocked, and the second fork of a detached start.

/// Unblocks every signal in a child about to exec. The daemon and the TUI
/// block SIGTERM, SIGHUP and SIGINT in all their threads (they wait for
/// them in one, shutdown.rs); a child inherits that mask across fork and
/// exec, and std leaves it as is: without this, a PDEATHSIG SIGTERM would
/// stay pending forever, and an application launched from the bar would
/// ignore SIGTERM. Dispositions survive exec too: a daemon started with SIGINT
/// ignored (`nohup`, a background script) would hand that to its children, and a
/// recorder stopped with SIGINT could never be stopped; every catchable signal
/// goes back to SIG_DFL. Async-signal-safe (sigemptyset, sigprocmask, signal).
pub(in crate::exec) fn unblock_signals() -> std::io::Result<()> {
    // SAFETY: a zero-filled sigset_t is valid storage, initialized by
    // sigemptyset; sigprocmask only changes the calling (child) process.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        if libc::sigprocmask(libc::SIG_SETMASK, &set, std::ptr::null_mut()) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // 1..32 are the standard signals, 34..=64 the real-time ones on Linux (32 and 33 are
        // reserved by glibc: signal() fails with EINVAL, as for SIGKILL and SIGSTOP; ignored).
        for sig in 1..=64 {
            if sig != libc::SIGKILL && sig != libc::SIGSTOP {
                libc::signal(sig, libc::SIG_DFL);
            }
        }
    }
    Ok(())
}

/// Forks a second time so the process that ultimately execs `prog` is never
/// our direct child: the first fork's child (the one `Command::spawn`
/// returns, reaped synchronously right after by `spawn`, above) exits
/// immediately here, while the second fork's child — about to be reparented
/// to init or the nearest subreaper — is the one that returns `Ok(())` and
/// lets `do_exec` proceed. Runs between fork and exec: only async-signal-safe
/// calls (sigprocmask via `unblock_signals`, fork, `_exit`); stdio, process
/// group and the rest of `Command`'s setup already happened before this
/// closure runs, and both forked copies inherit them identically. The
/// grandchild then calls `setsid`: its own session (fully detached: docs/decisions.md
/// "A launched program is never a child of the bar"), so no terminal or session leader of
/// ours can ever send it SIGHUP. It is not a group leader (the intermediate
/// is), so `setsid` cannot fail with EPERM; async-signal-safe.
pub(super) fn detach() -> std::io::Result<()> {
    unblock_signals()?;
    // SAFETY: fork(2), setsid(2) and _exit(2) are async-signal-safe; nothing
    // allocates and no `Drop` runs between the fork and the `_exit`/return below.
    match unsafe { libc::fork() } {
        -1 => Err(std::io::Error::last_os_error()),
        0 => {
            // Grandchild: its own session, then proceed to exec `prog`.
            // SAFETY: setsid(2) takes no argument; the grandchild is not a group leader.
            if unsafe { libc::setsid() } == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        }
        // intermediate: nothing left to do.
        // SAFETY: _exit(2) ends the process at once, running no destructor or handler.
        _ => unsafe { libc::_exit(0) },
    }
}
