//! How the daemon stops: the exit code, the grace a signal leaves the loop, and the shutdown.
//!
//! The shutdown closes what is open and drops the app. Moved out of `startup/run/mod.rs` for room.

use super::*;

/// The daemon's exit code depending on how the loop ended: 0 after a
/// requested stop (signal, `state.stop` cleanly raised) or an end of
/// session (`end_of_session`); 1 for any other failure of the calloop
/// dispatch loop (protocol error, bug…) — so a supervisor (systemd,
/// a session script) knows it must relaunch the bar, instead of believing it
/// exited on request.
pub(super) fn exit_code(dispatch_failure: bool) -> i32 {
    if dispatch_failure { 1 } else { 0 }
}

/// The time the guard leaves the loop after a signal before it forces the exit: `GRACE`, and the
/// recorder's `STOP_LIMIT` more while alpheus records, so the shutdown can wait for the recorder to
/// finish its file (docs/decisions.md, "Recording is the external tool's, driven and stopped by
/// alpheus").
pub(super) fn shutdown_grace(recording: bool) -> Duration {
    if recording { GRACE + alpheus_captures::output::RECORD_STOP_LIMIT } else { GRACE }
}

/// Closes the launcher and the quick notepad (which saves), drops the app (its surfaces), the socket, flushes the connection and says
/// the shutdown is over.
pub(super) fn shut_down(mut core: Core, launcher_server: Option<Rc<Server>>) {
    // A script still waiting gets "cancelled" (exit 1), not a cut connection.
    // Guarded like every launcher entry point: a launcher bug must not turn a
    // clean stop into a crash.
    core.state.launcher_guarded("shutdown", |app| app.launcher_close(CloseReason::Close));
    // The quick notepad saves what was typed (even after a failed autosave) and goes, guarded too.
    core.state.notes_guarded("shutdown", |app| app.notes_close(CloseReason::Close));
    // A selection in progress is cancelled: the daemon is stopping.
    core.state.select_guarded("shutdown", |app| app.select.close(crate::features::captures::select_app::SelectClose::Cancelled));
    // A pick in progress likewise: nothing is copied.
    core.state.pick_guarded("shutdown", |app| app.pick.close(crate::features::captures::pick_app::pick_close::PickClose::Cancelled));
    // A tool still open is closed; a recording gets SIGINT and at most two seconds to finish its file,
    // then its notice: before the executor kills its commands, and before the app goes.
    core.state.capture_shutdown();
    // A trial left open would outlive the daemon: its state from before goes out with the flush.
    let state = &mut core.state;
    crate::shell::guard::guarded("displays shutdown", || {
        state.displays.iter_mut().for_each(|d| d.shutdown(&state.qh, std::time::Instant::now()));
    });
    // Every child the executor registered is killed with its group and no new one starts: the
    // pw-dump stream, a launcher source's capture, a Shield action still waiting (a pkexec on its
    // password is cancelled; a privileged helper already running cannot be signalled and is left to
    // end, its output being /dev/null). The sound source then sees its stream end and may log one
    // `sound source down` line just before `shutdown`: accepted, it is the supervisor's own line.
    state.exec.stop_running();
    // The history is wiped before the app is dropped.
    state.clipboard_guarded("shutdown", |app| app.clipboard_shutdown());
    drop(core.state); // surfaces destroyed
    // The socket file goes now (Server's Drop), not with the loop: the
    // loop's sources may keep each other alive through LoopHandle clones.
    drop(launcher_server);
    let _ = core.conn.flush();
    FINISHED.store(true, Ordering::SeqCst);
    log("shutdown");
}

/// Unblocks the signals `block_signals` blocked: a mask survives `execv`, and the new image must
/// be stoppable.
pub(super) fn unblock_stop_signals() {
    // SAFETY: sigset_t is a plain C struct, initialised by sigemptyset before use; the mask is
    // read by pthread_sigmask during the call only.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in shutdown::STOP_SIGNALS {
            libc::sigaddset(&mut set, s);
        }
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
    }
}

/// The daemon starts again: the same program with the same arguments and environment, the same pid.
/// Called by `main` after `run` returned, so the lock, the socket and the Wayland connection are
/// closed, `shut_down` is done and no history survives. Comes back only when it failed: the exit
/// code (1, so a supervisor starts the bar).
pub fn exec_self() -> i32 {
    use std::os::unix::ffi::OsStringExt;
    log("settings: restarting");
    unblock_stop_signals();
    let args: Result<Vec<std::ffi::CString>, _> = std::env::args_os().map(|a| std::ffi::CString::new(a.into_vec())).collect();
    let Ok(args) = args else {
        log("settings: restart failed (InvalidInput)");
        return 1;
    };
    let mut argv: Vec<*const libc::c_char> = args.iter().map(|a| a.as_ptr()).collect();
    argv.push(std::ptr::null());
    // SAFETY: a NUL-terminated path and a null-terminated argv of NUL-terminated strings, all alive
    // for the call; on success it does not return.
    unsafe { libc::execv(c"/proc/self/exe".as_ptr(), argv.as_ptr()) };
    log(&format!("settings: restart failed ({:?})", io::Error::last_os_error().kind()));
    1
}
