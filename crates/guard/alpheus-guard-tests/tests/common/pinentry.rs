//! A fake gpg-agent on pipes for `alpheus-pinentry`: it starts the pinentry as gpg-agent does (a
//! child with its stdin and stdout as the Assuan channel), writes lines and reads the replies on a
//! thread. Never a real gpg-agent, card or key; the pinentry's environment is cleared and points at
//! the test's own runtime directory and compositor (or none). Not a module of `common` (whose
//! `mod.rs` sits at its size ceiling): a test declares it next to `mod common;` with `#[path]`.

#![allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]

use crate::common::GroupChild;
use crate::common::polkit::{build_sibling, coreutils};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// The binary under test: `ALPHEUS_PINENTRY_UNDER_TEST`, or this tree's, built now in this build's
/// profile.
pub fn pinentry_binary() -> PathBuf {
    match std::env::var_os("ALPHEUS_PINENTRY_UNDER_TEST") {
        Some(path) => PathBuf::from(path),
        None => build_sibling("alpheus-pinentry"),
    }
}

/// The agent's end of the pipes, and the pinentry in its own process group (killed on drop).
pub struct FakeAgent {
    pub pinentry: GroupChild,
    to: Option<ChildStdin>,
    replies: Receiver<String>,
}

impl FakeAgent {
    /// Starts the pinentry on `wayland` (or no compositor) with `runtime` as its runtime and home
    /// directory, and reads its greeting.
    pub fn start(runtime: &Path, wayland: Option<&str>) -> FakeAgent {
        FakeAgent::spawn(runtime, wayland, false)
    }

    /// `start`, the pinentry in a user namespace of its own (same user, no mapping needed): this
    /// test, its namespace's owner, may then read its `/proc/<pid>/smaps_rollup` although the
    /// pinentry makes itself undumpable (`alpheus_card::harden`), which closes that file to the
    /// user's other processes.
    pub fn start_readable(runtime: &Path, wayland: Option<&str>) -> FakeAgent {
        FakeAgent::spawn(runtime, wayland, true)
    }

    fn spawn(runtime: &Path, wayland: Option<&str>, own_namespace: bool) -> FakeAgent {
        let mut command = Command::new(pinentry_binary());
        command
            .env_clear()
            .env("PATH", coreutils())
            .env("HOME", runtime)
            .env("XDG_RUNTIME_DIR", runtime)
            .env("XDG_CONFIG_HOME", runtime.join("config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if let Some(w) = wayland {
            command.env("WAYLAND_DISPLAY", w);
        }
        // SAFETY: prctl(2) and unshare(2) between fork and exec, both async-signal-safe: the
        // pinentry dies with the test even on a SIGKILL, in a user namespace of its own when asked.
        unsafe {
            command.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if own_namespace && libc::unshare(libc::CLONE_NEWUSER) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut pinentry = GroupChild::spawn(&mut command);
        let to = pinentry.stdin.take();
        let from = BufReader::new(pinentry.stdout.take().unwrap());
        let (sender, replies) = channel();
        // Ends with the pinentry's stdout.
        std::thread::spawn(move || {
            for line in from.lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let agent = FakeAgent { pinentry, to, replies };
        agent.expect("OK Pleased to meet you", Duration::from_secs(10));
        agent
    }

    pub fn pid(&self) -> u32 {
        self.pinentry.id()
    }

    /// Writes one line to the pinentry.
    pub fn send(&mut self, line: &str) {
        let to = self.to.as_mut().expect("the pipe is open");
        writeln!(to, "{line}").unwrap();
        to.flush().unwrap();
    }

    /// The next reply within `within`, if one comes.
    pub fn reply(&self, within: Duration) -> Option<String> {
        self.replies.recv_timeout(within).ok()
    }

    /// The next reply is `want`, within `within`.
    pub fn expect(&self, want: &str, within: Duration) {
        assert_eq!(self.reply(within).as_deref(), Some(want));
    }

    /// Sends `line` and expects `want` back within 10 s.
    pub fn ask(&mut self, line: &str, want: &str) {
        self.send(line);
        self.expect(want, Duration::from_secs(10));
    }

    /// No reply comes for `quiet`.
    pub fn silent(&self, quiet: Duration) {
        assert_eq!(self.reply(quiet), None);
    }

    /// Closes the agent's end of stdin, as gpg-agent does when it gives up on its pinentry.
    pub fn close(&mut self) {
        self.to = None;
    }

    /// The pinentry's exit code within `within`; None when it is still running.
    pub fn exit(&mut self, within: Duration) -> Option<i32> {
        let end = Instant::now() + within;
        loop {
            if let Some(status) = self.pinentry.try_wait().unwrap() {
                return Some(status.code().unwrap_or(-1));
            }
            if Instant::now() >= end {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
