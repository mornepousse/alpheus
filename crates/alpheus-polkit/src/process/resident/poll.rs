//! The resident's loop: one `poll` with no timeout, and what each wake does.

use super::{Ending, Resident, is_disconnect, is_owner_change};
use crate::log::log;
use crate::polkitd::effect::Effect;
use crate::process::prompt::Prompt;
use crate::process::prompt::outcome::PromptOutcome;
use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::time::Duration;

impl Resident {
    /// Applies effects until none is left: a prompt that cannot start answers `Failed` at once,
    /// which can start the next queued one.
    pub(super) fn apply(&mut self, effects: Vec<Effect>) {
        let mut todo: VecDeque<Effect> = effects.into();
        while let Some(effect) = todo.pop_front() {
            match effect {
                Effect::Send(m) => {
                    let _ = self.channel.send(m);
                }
                Effect::Stop => {
                    if let Some(p) = &self.prompt {
                        p.stop();
                    }
                }
                Effect::Start(request) => {
                    if let Ok(p) = Prompt::start(&self.prompt_bin, &request) {
                        self.prompt = Some(p);
                    } else {
                        log("prompt failed");
                        todo.extend(self.agent.on_prompt_exit(PromptOutcome::Failed));
                    }
                }
            }
        }
        self.channel.flush();
    }

    /// Pops what libdbus holds; `Some` when the loop must end.
    fn drain(&mut self) -> Option<Ending> {
        while let Some(m) = self.channel.pop_message() {
            if is_owner_change(&m) {
                log("polkit restarted");
                return Some(Ending::Failure);
            }
            if is_disconnect(&m) {
                log("bus lost");
                return Some(Ending::Failure);
            }
            let effects = self.agent.on_call(m);
            self.apply(effects);
        }
        (!self.channel.is_connected()).then(|| {
            log("bus lost");
            Ending::Failure
        })
    }

    fn prompt_ended(&mut self) {
        let Some(prompt) = self.prompt.take() else { return };
        let outcome = prompt.reap();
        if outcome == PromptOutcome::Failed {
            log("prompt failed");
        }
        let effects = self.agent.on_prompt_exit(outcome);
        self.apply(effects);
    }

    /// One `poll`, no timeout, then what woke it.
    pub(super) fn run(&mut self, signals: &OwnedFd) -> Ending {
        let bus = self.channel.watch().fd;
        // What a blocking call during registration left queued would not wake the poll.
        if let Some(end) = self.drain() {
            return end;
        }
        loop {
            let mut fds = [
                libc::pollfd { fd: bus, events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: signals.as_raw_fd(), events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: self.prompt.as_ref().map_or(-1, |p| p.pidfd().as_raw_fd()), events: libc::POLLIN, revents: 0 },
            ];
            // SAFETY: `fds` is three valid pollfds and the count says so; a negative fd is ignored.
            let n = unsafe { libc::poll(fds.as_mut_ptr(), 3, -1) };
            if n < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Ending::Failure;
            }
            if fds[1].revents != 0 {
                return Ending::Signal;
            }
            if fds[2].revents != 0 {
                self.prompt_ended();
            }
            if fds[0].revents != 0 && self.channel.read_write(Some(Duration::ZERO)).is_err() {
                log("bus lost");
                return Ending::Failure;
            }
            // Every pass ends by popping what libdbus holds: a `flush` (in `apply`) can read
            // messages into its queue without the bus fd waking the next poll.
            if let Some(end) = self.drain() {
                return end;
            }
        }
    }
}
