//! One conversation with polkit's authentication helper, over its socket or as a setuid child.
//!
//! Never:
//! - wrap the helper's stdin in a `BufWriter`: `write_response` wipes its copy only when the
//!   writer is unbuffered;
//! - kill a setuid helper: it runs as root and cannot be signalled; closing its pipes ends it;
//! - log what the helper says or the path it was found at.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use alpheus_common::polkit_request::HelperPaths;

use crate::helper_protocol::{HelperLine, LineBuffer, write_response};

enum Stream {
    Socket(UnixStream),
    Pipes { stdin: Option<ChildStdin>, stdout: ChildStdout, child: Option<Child> },
}

pub struct HelperSession {
    stream: Stream,
    lines: LineBuffer,
    asked: bool,
    finished: bool,
}

/// A newline in the user or the cookie would end the line early and smuggle in a second one.
fn check_line(s: &str) -> io::Result<()> {
    if s.contains('\n') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    Ok(())
}

fn set_nonblocking(fd: BorrowedFd<'_>) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: plain fcntl on a descriptor we hold.
    unsafe {
        let flags = libc::fcntl(fd.as_raw_fd(), libc::F_GETFL);
        if flags < 0 || libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// The stream ended (or broke): a failure, unless the helper already said how it went.
fn end(finished: &mut bool, out: &mut Vec<HelperLine>) {
    *finished = true;
    if !out.iter().any(|l| matches!(l, HelperLine::Success | HelperLine::Failure)) {
        out.push(HelperLine::Failure);
    }
}

impl HelperSession {
    fn new(stream: Stream) -> HelperSession {
        HelperSession { stream, lines: LineBuffer::new(), asked: false, finished: false }
    }

    /// The socket when it answers, else the setuid helper, else `NotFound`.
    pub fn open(paths: &HelperPaths, user: &str, cookie: &str) -> io::Result<HelperSession> {
        if let Some(socket) = &paths.socket
            && let Ok(stream) = UnixStream::connect(socket)
        {
            return Self::over_socket(stream, user, cookie);
        }
        match &paths.setuid {
            Some(path) => Self::spawn_setuid(path, user, cookie),
            None => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    pub fn over_socket(mut stream: UnixStream, user: &str, cookie: &str) -> io::Result<HelperSession> {
        check_line(user)?;
        check_line(cookie)?;
        stream.write_all(format!("{user}\n{cookie}\n").as_bytes())?;
        stream.set_nonblocking(true)?;
        Ok(Self::new(Stream::Socket(stream)))
    }

    pub fn spawn_setuid(path: &Path, user: &str, cookie: &str) -> io::Result<HelperSession> {
        check_line(user)?;
        check_line(cookie)?;
        let mut child = Command::new(path).arg(user).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        };
        let ready = stdin.write_all(format!("{cookie}\n").as_bytes()).and_then(|()| set_nonblocking(stdout.as_fd()));
        if let Err(e) = ready {
            drop(stdin);
            let _ = child.try_wait();
            return Err(e);
        }
        Ok(Self::new(Stream::Pipes { stdin: Some(stdin), stdout, child: Some(child) }))
    }

    pub fn read_fd(&self) -> BorrowedFd<'_> {
        match &self.stream {
            Stream::Socket(s) => s.as_fd(),
            Stream::Pipes { stdout, .. } => stdout.as_fd(),
        }
    }

    /// Everything the helper has said so far. An end of stream before `SUCCESS` or `FAILURE`
    /// counts as `FAILURE`; after the end, nothing more.
    pub fn read_available(&mut self) -> Vec<HelperLine> {
        let mut out = Vec::new();
        if self.finished {
            return out;
        }
        let mut buf = [0u8; 1024];
        loop {
            let n = match &mut self.stream {
                Stream::Socket(s) => s.read(&mut buf),
                Stream::Pipes { stdout, .. } => stdout.read(&mut buf),
            };
            match n {
                Ok(0) => {
                    end(&mut self.finished, &mut out);
                    break;
                }
                Ok(n) => out.extend(self.lines.push(&buf[..n])),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    end(&mut self.finished, &mut out);
                    break;
                }
            }
        }
        // Nothing after the verdict counts.
        if let Some(i) = out.iter().position(|l| matches!(l, HelperLine::Success | HelperLine::Failure)) {
            out.truncate(i + 1);
        }
        for line in &out {
            match line {
                HelperLine::EchoOff(_) | HelperLine::EchoOn(_) => self.asked = true,
                HelperLine::Success | HelperLine::Failure => self.finished = true,
                _ => {}
            }
        }
        out
    }

    /// Ends the session: closes the helper's pipes (EOF in its `fgets`), and hands back the setuid
    /// child if it has not ended yet, for the caller to `reap` later. It runs as root: never killed.
    pub fn release(mut self) -> Option<Child> {
        self.release_inner()
    }

    fn release_inner(&mut self) -> Option<Child> {
        let Stream::Pipes { stdin, child, .. } = &mut self.stream else { return None };
        drop(stdin.take());
        let mut child = child.take()?;
        matches!(child.try_wait(), Ok(None)).then_some(child)
    }

    pub fn asked(&self) -> bool {
        self.asked
    }

    /// Sends one answer; the writers are unbuffered, so the copy `write_response` makes is wiped.
    pub fn respond(&mut self, secret: &[u8]) -> io::Result<()> {
        match &mut self.stream {
            Stream::Socket(s) => write_response(s, secret),
            Stream::Pipes { stdin: Some(stdin), .. } => write_response(stdin, secret),
            Stream::Pipes { stdin: None, .. } => Err(io::Error::from(io::ErrorKind::BrokenPipe)),
        }
    }
}

impl Drop for HelperSession {
    fn drop(&mut self) {
        // The caller should `release` instead and keep the child until it is gone; this is the
        // last resort and reaps only a helper that already ended.
        drop(self.release_inner());
    }
}

/// Reaps the children in `children` that have ended; the others stay. Never kills: a setuid helper
/// runs as root and ends by itself once its pipes are closed.
pub fn reap(children: &mut Vec<Child>) {
    children.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
}

#[cfg(test)]
mod tests;
