//! A watched program fed one line at a time (`Executor::spawn_fed`): the handle over its two
//! non-blocking pipes. The parent's ends close first, then the child is killed and reaped.
//!
//! Never wait: a write that the pipe cannot take whole is refused (`a_full_pipe_is_refused_not_waited`).

use super::system::io_err;
use super::watched::WatchedChild;
use super::{ExecError, Fed, MAX_INPUT, MAX_REPLY, Replies, Watched};
use std::io::{Read, Write};
use std::time::Duration;

/// `child`, started with piped standard input and output, as a fed program: the parent's ends
/// made non-blocking (a pipe's two ends are two descriptions).
pub(super) fn wrap(mut child: WatchedChild) -> Result<Box<dyn Fed>, ExecError> {
    let (Some(stdin), Some(stdout)) = (child.child.stdin.take(), child.child.stdout.take()) else {
        return Err(ExecError::Io("no pipes for the program".into()));
    };
    let (input, output) = (std::fs::File::from(std::os::fd::OwnedFd::from(stdin)), std::fs::File::from(std::os::fd::OwnedFd::from(stdout)));
    if set_nonblocking(&input).is_err() || set_nonblocking(&output).is_err() {
        return Err(ExecError::Io("pipes of the program".into()));
    }
    Ok(Box::new(FedChild { input: Some(input), output, partial: Vec::new(), too_long: false, child }))
}

fn set_nonblocking(file: &std::fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: fcntl on a descriptor `file` owns, with plain integer arguments.
    unsafe {
        let flags = libc::fcntl(file.as_raw_fd(), libc::F_GETFL);
        if flags < 0 || libc::fcntl(file.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// `spawn_fed`'s program: a watched child and its two pipes. The pipes are the fields before the
/// child, so a drop closes them first, then kills and reaps.
struct FedChild {
    input: Option<std::fs::File>,
    output: std::fs::File,
    /// The start of a line not yet ended.
    partial: Vec<u8>,
    too_long: bool,
    child: WatchedChild,
}

impl Fed for FedChild {
    fn send(&mut self, line: &[u8]) -> Result<(), ExecError> {
        if line.len() >= MAX_INPUT || line.contains(&b'\n') {
            return Err(ExecError::Io("a line of one page and no break".into()));
        }
        let Some(input) = self.input.as_mut() else { return Err(ExecError::Io("the input is closed".into())) };
        let mut buf = Vec::with_capacity(line.len() + 1);
        buf.extend_from_slice(line);
        buf.push(b'\n');
        // One write of at most a page into a non-blocking pipe: whole or nothing, never a wait.
        match input.write(&buf) {
            Ok(n) if n == buf.len() => Ok(()),
            Ok(_) => Err(ExecError::Io("the pipe took part of a line".into())),
            Err(e) => Err(io_err(e)),
        }
    }

    fn close_input(&mut self) {
        self.input = None;
    }

    fn reply_fd(&self) -> Option<std::os::fd::OwnedFd> {
        self.output.try_clone().ok().map(std::os::fd::OwnedFd::from)
    }

    fn replies(&mut self, lines: &mut Vec<String>) -> Replies {
        if self.too_long {
            return Replies::TooLong;
        }
        let mut chunk = [0u8; 1024];
        // A bounded read per call (a pipe holds 64 KB): a chatty program is read again at the next wake.
        for _ in 0..64 {
            let n = match self.output.read(&mut chunk) {
                Ok(0) => return Replies::Closed,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Replies::Open,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return Replies::Closed,
            };
            self.partial.extend_from_slice(&chunk[..n]);
            while let Some(at) = self.partial.iter().position(|b| *b == b'\n') {
                if at > MAX_REPLY {
                    self.too_long = true;
                    self.partial = Vec::new();
                    return Replies::TooLong;
                }
                lines.push(String::from_utf8_lossy(&self.partial[..at]).into_owned());
                self.partial.drain(..=at);
            }
            if self.partial.len() > MAX_REPLY {
                self.too_long = true;
                self.partial = Vec::new();
                return Replies::TooLong;
            }
        }
        Replies::Open
    }
}

impl Watched for FedChild {
    fn exit_fd(&self) -> Option<std::os::fd::OwnedFd> {
        self.child.exit_fd()
    }
    fn try_exit(&mut self) -> Option<Option<i32>> {
        self.child.try_exit()
    }
    fn interrupt(&mut self) -> bool {
        self.child.interrupt()
    }
    fn terminate(&mut self) -> bool {
        self.child.terminate()
    }
    fn pause(&mut self) -> bool {
        self.child.pause()
    }
    fn resume(&mut self) -> bool {
        self.child.resume()
    }
    fn wait_exit(&mut self, limit: Duration) -> Option<Option<i32>> {
        self.child.wait_exit(limit)
    }
    fn pid(&self) -> Option<u32> {
        self.child.pid()
    }
    fn release(mut self: Box<Self>) {
        self.child.released = true;
    }
}
