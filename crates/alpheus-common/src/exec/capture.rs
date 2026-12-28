//! The reading half of a capture: where a read is cut, how it stops, and the loop that reads.
//!
//! `Cutter` cuts a read, `Stop` says how it stops, `read_until` is the loop that watches the
//! pipe, the child, the delay and the caps, and `ChildStream` is what a `stream` hands back.

use std::io::Read;
use std::process::{Child, ChildStdout};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::captured::limits::CaptureLimits;
use super::system::{Running, exited, kill_group};

/// How often a quiet read checks whether the command already ended (a child it left behind may
/// keep the pipe open long after): only while a capture runs, never at rest.
const EXIT_CHECK: Duration = Duration::from_millis(25);

/// How `read_until` stopped.
pub(super) enum Stop {
    Exited,
    TimedOut,
    Capped,
}

/// Where the read is cut once a cap is passed: just after the `max_lines`-th line when anything
/// follows it, or at `max_bytes`. Incremental: the buffer only grows between calls, and each byte is
/// scanned for newlines once (a line per write stays linear).
#[derive(Default)]
pub(super) struct Cutter {
    /// Bytes already scanned, and the newlines among them.
    scanned: usize,
    lines: usize,
    /// Just after the `max_lines`-th newline, once seen.
    line_end: Option<usize>,
}

/// A command started by `stream`: reading it reads its standard output;
/// dropping it kills its process group (if `kill_running` hasn't already)
/// and reaps it, so a stream never leaves anything behind.
pub(super) struct ChildStream {
    pub(super) child: Child,
    pub(super) stdout: ChildStdout,
    pub(super) running: Arc<Mutex<Running>>,
}

impl Cutter {
    /// The cut for `bytes` (the previous call's bytes plus what was read since), None while within
    /// both caps.
    pub(super) fn cut(&mut self, bytes: &[u8], limits: &CaptureLimits) -> Option<usize> {
        if limits.max_lines == 0 {
            self.line_end = Some(0);
        }
        if self.line_end.is_none() {
            for (i, b) in bytes[self.scanned..].iter().enumerate() {
                if *b == b'\n' {
                    self.lines += 1;
                    if self.lines == limits.max_lines {
                        self.line_end = Some(self.scanned + i + 1);
                        break;
                    }
                }
            }
            self.scanned = bytes.len();
        }
        match self.line_end {
            Some(end) if bytes.len() > end => Some(end.min(limits.max_bytes)),
            _ if bytes.len() > limits.max_bytes => Some(limits.max_bytes),
            _ => None,
        }
    }
}

/// The cut for a whole buffer at once: the reference the incremental cut is tested against.
#[cfg(test)]
pub(super) fn cut_at(bytes: &[u8], limits: &CaptureLimits) -> Option<usize> {
    Cutter::default().cut(bytes, limits)
}

/// Waits up to `ms` for `fd` to be readable: true when a read would not block (data, end of file
/// or an error to read), false when quiet or interrupted.
pub(super) fn readable(fd: std::os::fd::RawFd, ms: i32) -> Result<bool, ()> {
    let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid pollfd, alive for the duration of the call.
    match unsafe { libc::poll(&mut p, 1, ms) } {
        r if r > 0 => Ok(true),
        0 => Ok(false),
        _ if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => Ok(false),
        _ => Err(()),
    }
}

/// Reads `out` until the command `pid` ends, the deadline (from `start`) passes or a cap is passed.
/// `chunk` is the caller's scratch array: what the command wrote passes through it, so it is wiped
/// before returning (a password would otherwise stay in the stack frame).
pub(super) fn read_until(out: &mut ChildStdout, pid: u32, start: Instant, limits: &CaptureLimits, chunk: &mut [u8]) -> (Vec<u8>, Stop) {
    let r = read_loop(out, pid, start, limits, chunk);
    wipe(chunk);
    r
}

/// Zeroes `b` with volatile writes the optimiser may not drop.
pub(super) fn wipe(b: &mut [u8]) {
    for byte in b.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, exclusive reference to one initialised u8.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Truncates `bytes` to `at`; what is dropped (the byte read past the cap) would stay in the
/// buffer's spare room, so it is wiped first.
fn drop_from(bytes: &mut Vec<u8>, at: usize) {
    wipe(&mut bytes[at..]);
    bytes.truncate(at);
}

/// How much the next read may take: up to one byte past the cap, never more than the array holds.
fn room(limits: &CaptureLimits, have: usize, array: usize) -> usize {
    limits.max_bytes.saturating_add(1).saturating_sub(have).clamp(1, array)
}

fn read_loop(out: &mut ChildStdout, pid: u32, start: Instant, limits: &CaptureLimits, chunk: &mut [u8]) -> (Vec<u8>, Stop) {
    use std::os::fd::AsRawFd;
    let (fd, array) = (out.as_raw_fd(), chunk.len());
    // Room for one byte past the cap and no more is ever read, so a small cap (a password's) never
    // reallocates the buffer: a growth would leave an unwiped copy behind.
    let mut bytes = Vec::with_capacity(limits.max_bytes.saturating_add(1).min(array));
    let mut cutter = Cutter::default();
    let mut eof = false;
    // The command is gone and its group killed: no wait any more, but what was written before may
    // still sit in the pipe — read until end of file or until nothing is ready. A write racing the
    // kill (between the last poll(0) and the SIGKILL's delivery) is lost; no test can force that
    // window, and those bytes came after the command's own end anyway.
    let mut draining = false;
    // When the command's exit was last checked: at least every EXIT_CHECK, quiet pipe or not, so a
    // child it left behind writing on and on cannot keep the read going.
    let mut checked = Instant::now();
    loop {
        let Some(left) = limits.deadline.checked_sub(start.elapsed()).filter(|d| !d.is_zero()) else {
            return (bytes, Stop::TimedOut);
        };
        if eof {
            if draining {
                return (bytes, Stop::Exited);
            }
            // The pipe closed: the command itself must still end within the deadline.
            match exited(pid) {
                Ok(false) => std::thread::sleep(left.min(EXIT_CHECK)),
                _ => return (bytes, Stop::Exited),
            }
            continue;
        }
        if !draining && checked.elapsed() >= EXIT_CHECK {
            checked = Instant::now();
            draining = ended(pid);
        }
        let ms = if draining { 0 } else { i32::try_from(left.min(EXIT_CHECK).as_millis()).unwrap_or(i32::MAX).max(1) };
        match readable(fd, ms) {
            Err(()) => eof = true,
            Ok(false) if draining => return (bytes, Stop::Exited),
            // Quiet: the command may be gone while something it started keeps the pipe open.
            Ok(false) => {
                checked = Instant::now();
                draining = ended(pid);
            }
            Ok(true) => match out.read(&mut chunk[..room(limits, bytes.len(), array)]) {
                Ok(0) => eof = true,
                Ok(n) => {
                    bytes.extend_from_slice(&chunk[..n]);
                    if let Some(at) = cutter.cut(&bytes, limits) {
                        drop_from(&mut bytes, at);
                        return (bytes, Stop::Capped);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => eof = true,
            },
        }
    }
}

/// Has the command `pid` ended? If so its group is killed at once: whatever it left behind stops
/// writing, and the drain that follows meets the end of the pipe. The leader is not reaped yet
/// (`exited` waits with WNOWAIT): its PID, the group's, is still ours.
pub(super) fn ended(pid: u32) -> bool {
    match exited(pid) {
        Ok(true) => {
            kill_group(pid);
            true
        }
        Ok(false) => false,
        // waitid failing on our own unreaped child: stop waiting for it, read what is there.
        Err(_) => true,
    }
}

impl Read for ChildStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.stdout.read(buf)
    }
}

impl Drop for ChildStream {
    fn drop(&mut self) {
        let pid = self.child.id();
        {
            // Never panic in a drop: a poisoned lock still holds a valid set.
            let mut guard = self.running.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            // Still listed = not killed by `kill_running`, not reaped: its
            // PID (= PGID) is still ours.
            if guard.pids.remove(&pid) {
                kill_group(pid);
            }
        }
        let _ = self.child.wait();
    }
}
