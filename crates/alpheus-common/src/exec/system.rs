//! The real executor: `SystemExecutor`, the process spawning it relies on (detached groups,
//! signal masks, pidfds) and the handle of a watched child.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::capture::{ChildStream, Stop, read_until, readable};
use super::{CaptureEnd, CaptureLimits, Captured, ExecError, Executor, Fed, MAX_INPUT, Output, Stream, Watched, WatchedInput};

/// PIDs of the commands in progress — `run`s, and `stream`s not yet dropped —
/// and a closing lock: once set to `true` by `kill_running`, it forbids any
/// new launch — before and after the call alike, never a window where a
/// tool could start without our knowing, and therefore without our being
/// able to kill it.
#[derive(Default)]
pub(super) struct Running {
    pub(super) pids: HashSet<u32>,
    pub(super) closed: bool,
}

/// Real executor: `std::process`, a maximum delay per command.
pub struct SystemExecutor {
    timeout: Duration,
    pub(super) running: Arc<Mutex<Running>>,
}

impl SystemExecutor {
    pub fn new(timeout: Duration) -> Self {
        SystemExecutor { timeout, running: Arc::new(Mutex::new(Running::default())) }
    }

    /// Kills the commands still in progress and closes the door: alpheus
    /// leaves nothing behind, and nothing can start after this.
    pub fn kill_running(&self) {
        let mut guard = self.running.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.closed = true;
        // Killed with the lock held: a PID only leaves the list under this
        // same lock — `run` reaps its child and removes it in one go, a
        // stream's drop removes it before killing and reaping it — so every
        // PID targeted here has not yet been reaped: it cannot have been
        // reused. The whole group is killed: grandchildren (`sh -c '… &'`)
        // included.
        for pid in guard.pids.drain() {
            kill_group(pid);
        }
    }
}

/// kill(2) target for process group `pgid`: `-pgid`, only if `pgid` could be
/// the PID of one of our children. Never `-1` (every process of the user)
/// nor `0` (our own group). Pure function: tested without ever sending a signal.
pub(super) fn group_target(pgid: u32) -> Option<libc::pid_t> {
    let p = libc::pid_t::try_from(pgid).ok()?;
    (p > 1).then_some(-p)
}

/// Sends `signal` to the process group `pid` leads, and to `pid` itself when it left that group
/// (the group may outlive it through a helper, so a group kill that succeeds proves nothing about
/// the program): a stop reaches both. Only for our own child not yet reaped, whose pid therefore
/// cannot be another process's. True when a signal was sent.
pub(super) fn signal_group_and_pid(pid: u32, signal: libc::c_int) -> bool {
    let Some(target) = group_target(pid) else { return false };
    // SAFETY: kill(2) towards the group our child leads, created at its launch; no pointer.
    let group = unsafe { libc::kill(target, signal) } == 0;
    // Still in its own group: the signal above reached it, a second one would be a second SIGINT.
    // SAFETY: getpgid(2) on our unreaped child (`-target` is its pid, above 1); no pointer.
    if unsafe { libc::getpgid(-target) } == -target {
        return group;
    }
    // SAFETY: kill(2) towards our unreaped child itself; no pointer.
    let direct = unsafe { libc::kill(-target, signal) } == 0;
    group || direct
}

/// Waits for `child`; on a failure the bytes read from it (a secret, maybe) are wiped first.
fn reap(child: &mut Child, bytes: &mut [u8]) -> Result<ExitStatus, ExecError> {
    child.wait().map_err(|e| {
        super::capture::wipe(bytes);
        ExecError::Io(e.to_string())
    })
}

/// Kills the whole process group `pgid` (a child launched with
/// `.process_group(0)` and its descendants). Only called for a child not
/// yet reaped, whose PID is therefore still its own.
pub(super) fn kill_group(pgid: u32) {
    let Some(target) = group_target(pgid) else { return };
    assert!(target < -1, "dangerous group target: {target}");
    // SAFETY: kill(2) targets only group `pgid`, created by us; no pointer involved.
    unsafe { libc::kill(target, libc::SIGKILL) };
}

/// Has the child `pid` finished? Queries without reaping it (WNOWAIT): as
/// long as it is not reaped, its PID cannot be reused.
pub(super) fn exited(pid: u32) -> Result<bool, ExecError> {
    let id = libc::id_t::from(pid);
    // SAFETY: siginfo_t is a plain C struct, valid when zero-filled.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid struct that lives for the duration of the call.
    let r = unsafe { libc::waitid(libc::P_PID, id, &mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) };
    if r == -1 {
        return Err(ExecError::Io(std::io::Error::last_os_error().to_string()));
    }
    // SAFETY: with WNOHANG, si_pid is 0 as long as nothing has changed.
    Ok(unsafe { info.si_pid() } != 0)
}

/// Blocks until the child `pid` has ended, without reaping it (WNOWAIT).
fn wait_exited(pid: u32) {
    let id = libc::id_t::from(pid);
    loop {
        // SAFETY: siginfo_t is a plain C struct, valid when zero-filled.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is a valid struct that lives for the duration of the call.
        let r = unsafe { libc::waitid(libc::P_PID, id, &mut info, libc::WEXITED | libc::WNOWAIT) };
        if r == 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return;
        }
    }
}

pub(super) fn io_err(e: std::io::Error) -> ExecError {
    if e.kind() == std::io::ErrorKind::NotFound { ExecError::NotFound } else { ExecError::Io(e.to_string()) }
}

/// Drains a pipe to the end on a separate thread: output bigger than the
/// pipe's buffer cannot block waiting for the process.
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// Unblocks every signal in a child about to exec. The daemon and the TUI
/// block SIGTERM, SIGHUP and SIGINT in all their threads (they wait for
/// them in one, shutdown.rs); a child inherits that mask across fork and
/// exec, and std leaves it as is: without this, a PDEATHSIG SIGTERM would
/// stay pending forever, and an application launched from the bar would
/// ignore SIGTERM. Dispositions survive exec too: a daemon started with SIGINT
/// ignored (`nohup`, a background script) would hand that to its children, and a
/// recorder stopped with SIGINT could never be stopped; every catchable signal
/// goes back to SIG_DFL. Async-signal-safe (sigemptyset, sigprocmask, signal).
fn unblock_signals() -> std::io::Result<()> {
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
fn detach() -> std::io::Result<()> {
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

/// Launches `prog args…` fully detached (double fork), outputs discarded,
/// never waiting for it. Returns the INTERMEDIATE's PID — reaped
/// synchronously before returning, kept only so tests can confirm it is
/// never left as a zombie; callers otherwise have no use for it. The
/// grandchild that actually execs `prog` is reparented to init (or the
/// nearest subreaper) the instant the intermediate exits (see `detach`), so
/// no zombie is ever left for alpheus to clean up, and nothing of ours keeps
/// running once `prog` has started — a click never leaves a resident reaper
/// thread behind for as long as the program runs. The grandchild's
/// protection is now its own session (`setsid` in `detach`), not merely a
/// process group; the intermediate below still
/// gets its own process group, though it only lives long enough to fork
/// again and exit. Signal mask unblocked, stdio nulled, not killed by
/// `kill_running` (never registered in `Running`: a spawned program
/// outlives the daemon, e.g. the lock screen must survive alpheus
/// restarting).
pub(super) fn spawn_detached(prog: &str, args: &[&str]) -> Result<u32, ExecError> {
    let mut intermediate = detached_command(prog, args, Stdio::null()).spawn().map_err(io_err)?;
    let pid = intermediate.id();
    let _ = intermediate.wait();
    Ok(pid)
}

/// An environment `Command::envs` can carry: names non-empty without `=` or NUL, values without NUL.
pub(crate) fn env_ok(env: &[(&str, &str)]) -> bool {
    env.iter().all(|(k, v)| !k.is_empty() && !k.contains(['=', '\0']) && !v.contains('\0'))
}

/// `spawn_detached` with `env` added to the inherited environment.
fn spawn_detached_with_env(prog: &str, args: &[&str], env: &[(&str, &str)], unset: &[&str]) -> Result<u32, ExecError> {
    if !env_ok(env) || unset.iter().any(|k| k.is_empty() || k.contains(['=', '\0'])) {
        return Err(ExecError::Io("invalid environment variable".into()));
    }
    let mut command = detached_command(prog, args, Stdio::null());
    for k in unset {
        command.env_remove(k);
    }
    let mut intermediate = command.envs(env.iter().copied()).spawn().map_err(io_err)?;
    let pid = intermediate.id();
    let _ = intermediate.wait();
    Ok(pid)
}

/// `spawn_detached`'s command: standard input as given, output and errors nulled, the intermediate's
/// own process group, then `detach` in the child (double fork, own session).
fn detached_command(prog: &str, args: &[&str], stdin: Stdio) -> Command {
    let mut command = Command::new(prog);
    command
        .args(args)
        .stdin(stdin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // The intermediate's own process group (it only lives long enough
        // to fork again and exit; the grandchild's protection is its own
        // session instead, via setsid in `detach`).
        .process_group(0);
    // SAFETY: `detach` runs in the child between fork and exec and only
    // makes async-signal-safe calls (sigprocmask, fork, setsid, _exit).
    unsafe { command.pre_exec(detach) };
    command
}

/// `spawn_detached` with a standard input: a pipe, its read end inherited by the grandchild across
/// the double fork; the parts written once the program is started (the pipe holds them all,
/// MAX_INPUT being one page), then the write end dropped: the program's end of file.
fn spawn_detached_with_input(prog: &str, args: &[&str], input: &[&[u8]]) -> Result<u32, ExecError> {
    let total: usize = input.iter().map(|p| p.len()).sum();
    if total > MAX_INPUT {
        return Err(ExecError::Io(format!("standard input of {total} bytes refused (at most {MAX_INPUT})")));
    }
    let mut intermediate = detached_command(prog, args, Stdio::piped()).spawn().map_err(io_err)?;
    let pid = intermediate.id();
    let written = match intermediate.stdin.take() {
        Some(mut stdin) => input.iter().try_for_each(|part| stdin.write_all(part)),
        None => Ok(()),
    };
    let _ = intermediate.wait();
    written.map_err(|e| ExecError::Io(e.to_string()))?;
    Ok(pid)
}

impl Executor for SystemExecutor {
    fn run(&self, prog: &str, args: &[&str]) -> Result<Output, ExecError> {
        // alpheus is shutting down (`kill_running` already called): no launch.
        if self.running.lock().unwrap().closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        let mut command = Command::new(prog);
        command
            .args(args)
            // Untranslated output: parsers expect English.
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Own process group (PGID = child's PID): on timeout or on
            // shutdown, we kill the group, grandchildren included.
            .process_group(0);
        // SAFETY: `unblock_signals` only makes async-signal-safe calls.
        unsafe { command.pre_exec(unblock_signals) };
        let mut child = command.spawn().map_err(io_err)?;
        let pid = child.id();
        {
            let mut guard = self.running.lock().unwrap();
            if guard.closed {
                // Shutdown happened between the check and the spawn: the
                // child was just born without our being able to announce it
                // to `kill_running`, which will therefore never kill it —
                // we kill it ourselves right away.
                drop(guard);
                kill_group(pid);
                let _ = child.kill();
                let _ = child.wait();
                return Err(ExecError::Io("alpheus is shutting down".into()));
            }
            guard.pids.insert(pid);
        }
        let out = drain(child.stdout.take());
        let err = drain(child.stderr.take());
        let start = Instant::now();
        let ended = loop {
            match exited(pid) {
                Ok(true) => break Ok(()),
                Ok(false) if start.elapsed() >= self.timeout => {
                    // Child not yet reaped: its PID (= PGID) is ours.
                    kill_group(pid);
                    break Err(ExecError::Timeout);
                }
                Ok(false) => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => break Err(e),
            }
        };
        // Removed from the list BEFORE being reaped (see `kill_running`).
        self.running.lock().unwrap().pids.remove(&pid);
        if let Err(e) = ended {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        let status = child.wait().map_err(|e| ExecError::Io(e.to_string()))?;
        Ok(Output { code: status.code(), stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
    }

    fn spawn(&self, prog: &str, args: &[&str]) -> Result<(), ExecError> {
        spawn_detached(prog, args).map(|_intermediate_pid| ())
    }

    fn spawn_with_input(&self, prog: &str, args: &[&str], input: &[&[u8]]) -> Result<(), ExecError> {
        spawn_detached_with_input(prog, args, input).map(|_intermediate_pid| ())
    }

    fn run_with_stdin_file(&self, prog: &str, args: &[&str], file: &std::path::Path, limit: Duration) -> Result<Option<i32>, ExecError> {
        if self.running.lock().unwrap_or_else(|p| p.into_inner()).closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        // Never through a link: the caller checked the file by its path, a link swapped in since must
        // not hand the program another file.
        let input = {
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(file).map_err(|e| ExecError::Io(e.to_string()))?
        };
        let mut command = Command::new(prog);
        command
            .args(args)
            // As `run`: untranslated, whatever the user's locale.
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::from(input))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        // The daemon blocks SIGTERM, SIGHUP and SIGINT in every thread: without this the program, and
        // what it leaves behind (`wl-copy` holding the clipboard), would ignore them for life.
        // SAFETY: `unblock_signals` only makes async-signal-safe calls.
        unsafe { command.pre_exec(unblock_signals) };
        let mut child = command.spawn().map_err(io_err)?;
        let Some(pidfd) = pidfd_open(child.id()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ExecError::Io("no pidfd for the program".into()));
        };
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.code()),
                Ok(None) => {}
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ExecError::Io(e.to_string()));
                }
            }
            let Some(left) = limit.checked_sub(start.elapsed()).filter(|d| !d.is_zero()) else {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ExecError::Timeout);
            };
            let ms = i32::try_from(left.as_millis()).unwrap_or(i32::MAX).max(1);
            // Readable means ended, quiet means the limit passed: no polling.
            if readable(std::os::fd::AsRawFd::as_raw_fd(&pidfd), ms).is_err() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ExecError::Io("the program could not be waited for".into()));
            }
        }
    }

    fn spawn_with_env(&self, prog: &str, args: &[&str], env: &[(&str, &str)], unset: &[&str]) -> Result<(), ExecError> {
        spawn_detached_with_env(prog, args, env, unset).map(|_intermediate_pid| ())
    }

    fn stream(&self, prog: &str, args: &[&str]) -> Result<Stream, ExecError> {
        if self.running.lock().unwrap().closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        let parent = std::process::id();
        let mut command = Command::new(prog);
        command.args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
        // SAFETY: the closure runs in the child between fork and exec and
        // only makes async-signal-safe calls (sigprocmask, prctl, getppid,
        // _exit).
        unsafe {
            command.pre_exec(move || {
                unblock_signals()?;
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // The parent already died between fork and prctl: nobody
                // will ever read us. PDEATHSIG follows the forking THREAD,
                // not the process, and getppid() can't tell whether that
                // thread is still alive — a harmless gap here: the only
                // stream's thread (`sound`) lives as long as the daemon,
                // so the thread dies only when the process does.
                if libc::getppid() as u32 != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(io_err)?;
        let pid = child.id();
        let Some(stdout) = child.stdout.take() else {
            kill_group(pid);
            let _ = child.wait();
            return Err(ExecError::Io("no standard output".into()));
        };
        {
            let mut guard = self.running.lock().unwrap();
            if guard.closed {
                // Shutdown between the check and the spawn (see `run`).
                drop(guard);
                kill_group(pid);
                let _ = child.wait();
                return Err(ExecError::Io("alpheus is shutting down".into()));
            }
            guard.pids.insert(pid);
        }
        Ok(Box::new(ChildStream { child, stdout, running: self.running.clone() }))
    }
    fn capture(&self, prog: &str, args: &[&str], limits: CaptureLimits) -> Result<Captured, ExecError> {
        if self.running.lock().unwrap_or_else(|p| p.into_inner()).closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        let parent = std::process::id();
        let start = Instant::now();
        let mut command = Command::new(prog);
        command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
        // SAFETY: the closure runs in the child between fork and exec and only makes
        // async-signal-safe calls (sigprocmask, prctl, getppid, _exit), as in `stream`.
        unsafe {
            command.pre_exec(move || {
                unblock_signals()?;
                // The reading thread gone (the daemon killed mid-read): the command goes too.
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() as u32 != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(io_err)?;
        let pid = child.id();
        let Some(mut stdout) = child.stdout.take() else {
            kill_group(pid);
            let _ = child.wait();
            return Err(ExecError::Io("no standard output".into()));
        };
        {
            let mut guard = self.running.lock().unwrap_or_else(|p| p.into_inner());
            if guard.closed {
                // Shutdown between the check and the spawn (see `run`).
                drop(guard);
                kill_group(pid);
                let _ = child.wait();
                return Err(ExecError::Io("alpheus is shutting down".into()));
            }
            guard.pids.insert(pid);
        }
        let mut chunk = [0u8; 16 * 1024];
        let (mut bytes, stop) = read_until(&mut stdout, pid, start, &limits, &mut chunk);
        {
            // Never panic here: a poisoned lock still holds a valid set. Still listed = neither
            // reaped nor killed by `kill_running`: its PID (= PGID) is still ours.
            let mut guard = self.running.lock().unwrap_or_else(|p| p.into_inner());
            if guard.pids.remove(&pid) {
                kill_group(pid);
            }
        }
        drop(stdout);
        let status = reap(&mut child, &mut bytes)?;
        let end = match stop {
            Stop::Exited => CaptureEnd::Exited(status.code()),
            Stop::TimedOut => CaptureEnd::TimedOut,
            Stop::Capped => CaptureEnd::Capped,
        };
        Ok(Captured { stdout: bytes, end })
    }

    fn run_silent(&self, prog: &str, args: &[&str]) -> Result<Option<i32>, ExecError> {
        if self.running.lock().unwrap_or_else(|p| p.into_inner()).closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        let parent = std::process::id();
        let mut command = Command::new(prog);
        command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        // SAFETY: as in `capture`: only async-signal-safe calls between fork and exec.
        unsafe {
            command.pre_exec(move || {
                unblock_signals()?;
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() as u32 != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(io_err)?;
        let pid = child.id();
        {
            let mut guard = self.running.lock().unwrap_or_else(|p| p.into_inner());
            if guard.closed {
                drop(guard);
                kill_group(pid);
                let _ = child.wait();
                return Err(ExecError::Io("alpheus is shutting down".into()));
            }
            guard.pids.insert(pid);
        }
        // Without reaping (WNOWAIT): the PID stays ours until it leaves the list, then it is reaped.
        wait_exited(pid);
        self.running.lock().unwrap_or_else(|p| p.into_inner()).pids.remove(&pid);
        let status = child.wait().map_err(|e| ExecError::Io(e.to_string()))?;
        Ok(status.code())
    }

    fn stop_running(&self) {
        self.kill_running();
    }

    fn spawn_watched(&self, prog: &str, args: &[&str], stdout: Option<&std::path::Path>) -> Result<Box<dyn Watched>, ExecError> {
        self.spawn_watched_as(prog, args, stdout, true, None)
    }

    fn spawn_watched_with_input(
        &self,
        prog: &str,
        args: &[&str],
        input: WatchedInput<'_>,
        stdout: Option<&std::path::Path>,
    ) -> Result<Box<dyn Watched>, ExecError> {
        self.spawn_watched_as(prog, args, stdout, true, Some(input))
    }

    fn spawn_watched_free(&self, prog: &str, args: &[&str]) -> Result<Box<dyn Watched>, ExecError> {
        self.spawn_watched_as(prog, args, None, false, None)
    }

    fn spawn_fed(&self, prog: &str, args: &[&str]) -> Result<Box<dyn Fed>, ExecError> {
        self.refuse_when_closed()?;
        let child = self.start_watched_child(prog, args, Stdio::piped(), Stdio::piped(), true)?;
        super::fed::wrap(child)
    }
}

impl SystemExecutor {
    /// The one start of a watched program: `die_with_parent` asks for SIGINT when the launching
    /// thread dies (`Executor::spawn_watched`), none for `spawn_watched_free`. `input` is the
    /// program's standard input (`/dev/null` without): checked, like the output file, before anything starts.
    fn spawn_watched_as(
        &self,
        prog: &str,
        args: &[&str],
        stdout: Option<&std::path::Path>,
        die_with_parent: bool,
        input: Option<WatchedInput<'_>>,
    ) -> Result<Box<dyn Watched>, ExecError> {
        self.refuse_when_closed()?;
        let (stdin, bytes) = watched_stdin(input)?;
        let out = watched_stdout(stdout)?;
        let mut child = self.start_watched_child(prog, args, stdin, out, die_with_parent)?;
        // One page at most, so the pipe holds it whole and this never waits for the program; a write
        // error is ignored: the end of the program is what judges it.
        if let (Some(mut pipe), Some(bytes)) = (child.child.stdin.take(), bytes) {
            let _ = pipe.write_all(bytes);
        }
        Ok(Box::new(child))
    }

    fn refuse_when_closed(&self) -> Result<(), ExecError> {
        if self.running.lock().unwrap_or_else(|p| p.into_inner()).closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        Ok(())
    }

    /// The child of a watched program with its pidfd, standard error nowhere.
    fn start_watched_child(
        &self,
        prog: &str,
        args: &[&str],
        stdin: Stdio,
        out: Stdio,
        die_with_parent: bool,
    ) -> Result<WatchedChild, ExecError> {
        let parent = std::process::id();
        let mut command = Command::new(prog);
        command.args(args).stdin(stdin).stdout(out).stderr(Stdio::null()).process_group(0);
        // SAFETY: as in `capture`: only async-signal-safe calls between fork and exec (sigprocmask,
        // prctl, getppid, _exit).
        unsafe {
            command.pre_exec(move || {
                unblock_signals()?;
                if die_with_parent {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    if libc::getppid() as u32 != parent {
                        libc::_exit(1);
                    }
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(io_err)?;
        let pid = child.id();
        // Without a pidfd nobody could hear the end without a thread or a timer: the program is
        // given up at once rather than left unwatched.
        let Some(pidfd) = pidfd_open(pid) else {
            kill_group(pid);
            let _ = child.wait();
            return Err(ExecError::Io("no pidfd for the program".into()));
        };
        Ok(WatchedChild { child, pidfd, ended: None, released: false })
    }
}

/// The standard output of a watched program: the file (created owner-only when missing, emptied
/// first, never through a link), else nowhere.
fn watched_stdout(stdout: Option<&std::path::Path>) -> Result<Stdio, ExecError> {
    let Some(path) = stdout else { return Ok(Stdio::null()) };
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        // Never through a link: one planted where the output goes is refused.
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| ExecError::Io(e.to_string()))?;
    Ok(Stdio::from(file))
}

/// The standard input of a watched program, and the bytes to write to its pipe once it runs:
/// refused (nothing started) past one page, or for a file that cannot be opened read-only, never
/// through a link. The caller makes the file 0600 in a private directory (a text that must not be
/// readable by others): this opens, it does not check.
fn watched_stdin(input: Option<WatchedInput<'_>>) -> Result<(Stdio, Option<&[u8]>), ExecError> {
    match input {
        None => Ok((Stdio::null(), None)),
        Some(WatchedInput::Bytes(bytes)) if bytes.len() > MAX_INPUT => {
            Err(ExecError::Io(format!("standard input of {} bytes refused (at most {MAX_INPUT})", bytes.len())))
        }
        Some(WatchedInput::Bytes(bytes)) => Ok((Stdio::piped(), Some(bytes))),
        Some(WatchedInput::File(path)) => {
            use std::os::unix::fs::OpenOptionsExt;
            let file = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(path)
                .map_err(|e| ExecError::Io(e.to_string()))?;
            Ok((Stdio::from(file), None))
        }
    }
}

/// A pidfd for our child `pid` (Linux 5.3 or later), None when the kernel cannot give one.
fn pidfd_open(pid: u32) -> Option<std::os::fd::OwnedFd> {
    use std::os::fd::FromRawFd;
    let pid = libc::pid_t::try_from(pid).ok()?;
    // SAFETY: pidfd_open(2) takes a pid and flags, no pointer; a result of 0 or more is a new
    // descriptor that nobody else owns, so `OwnedFd` may take it.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    let fd = libc::c_int::try_from(fd).ok().filter(|fd| *fd >= 0)?;
    // SAFETY: `fd` was just returned by the kernel to us alone (see above).
    Some(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) })
}

/// `spawn_watched`'s program: the child, its pidfd, and its end once reaped.
pub(super) struct WatchedChild {
    pub(super) child: Child,
    pidfd: std::os::fd::OwnedFd,
    ended: Option<Option<i32>>,
    /// Let run on (`release`): the drop leaves it alone.
    pub(super) released: bool,
}

impl Watched for WatchedChild {
    fn exit_fd(&self) -> Option<std::os::fd::OwnedFd> {
        self.pidfd.try_clone().ok()
    }

    fn try_exit(&mut self) -> Option<Option<i32>> {
        if self.ended.is_none() {
            // An error of waitpid on our own child cannot leave it running: it is counted as gone.
            match self.child.try_wait() {
                Ok(Some(status)) => self.ended = Some(status.code()),
                Ok(None) => {}
                Err(_) => self.ended = Some(None),
            }
        }
        self.ended
    }

    fn interrupt(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        let sent = signal_group_and_pid(self.child.id(), libc::SIGINT);
        // A stopped group keeps the signal pending: wake it, as a shell does for a stopped job.
        signal_group_and_pid(self.child.id(), libc::SIGCONT);
        sent
    }

    fn terminate(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        let sent = signal_group_and_pid(self.child.id(), libc::SIGTERM);
        // A stopped group keeps the signal pending: wake it, as a shell does for a stopped job.
        signal_group_and_pid(self.child.id(), libc::SIGCONT);
        sent
    }

    fn pause(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        signal_group_and_pid(self.child.id(), libc::SIGSTOP)
    }

    fn resume(&mut self) -> bool {
        if self.try_exit().is_some() {
            return false;
        }
        // Not reaped (try_exit just saw it running): its pid, its group's, is still ours.
        signal_group_and_pid(self.child.id(), libc::SIGCONT)
    }

    fn wait_exit(&mut self, limit: Duration) -> Option<Option<i32>> {
        use std::os::fd::AsRawFd;
        let start = Instant::now();
        while self.try_exit().is_none() {
            let Some(left) = limit.checked_sub(start.elapsed()).filter(|d| !d.is_zero()) else { break };
            let ms = i32::try_from(left.as_millis()).unwrap_or(i32::MAX).max(1);
            // Readable means ended; quiet means the limit passed; an error is read as an end below.
            if readable(self.pidfd.as_raw_fd(), ms).is_err() {
                break;
            }
        }
        self.try_exit()
    }

    fn pid(&self) -> Option<u32> {
        self.ended.is_none().then(|| self.child.id())
    }

    fn release(mut self: Box<Self>) {
        self.released = true;
    }
}

impl Drop for WatchedChild {
    fn drop(&mut self) {
        if !self.released && self.try_exit().is_none() {
            // Not reaped: the group is still the program's own, and its pid too if it left the group,
            // so the wait below never waits for a program the kill missed.
            signal_group_and_pid(self.child.id(), libc::SIGKILL);
            let _ = self.child.wait();
        }
    }
}

#[cfg(test)]
mod signal_tests {
    use super::*;

    /// The ignored-signals mask (`SigIgn`) of a child that inherited SIGHUP, SIGINT and SIGQUIT
    /// ignored (as from a `nohup` or a background script) and then went through `unblock_signals`
    /// before exec: none may stay ignored, or a recorder could never be stopped with SIGINT.
    #[test]
    fn a_child_starts_with_default_dispositions() {
        let mut command = Command::new("sh");
        command.arg("-c").arg("grep '^SigIgn:' /proc/self/status").stdout(Stdio::piped());
        // SAFETY: signal(2) and `unblock_signals` are async-signal-safe; only the child changes.
        unsafe {
            command.pre_exec(|| {
                for sig in [libc::SIGHUP, libc::SIGINT, libc::SIGQUIT] {
                    libc::signal(sig, libc::SIG_IGN);
                }
                unblock_signals()
            });
        }
        let out = command.output().expect("sh runs");
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(text.trim(), "SigIgn:\t0000000000000000", "no signal left ignored");
    }
}
