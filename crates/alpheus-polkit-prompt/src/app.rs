//! The prompt program: reads one request on stdin, shows the card over a dimmed screen, talks to
//! polkit's helper and exits with what happened. The card on screen is `alpheus_card::shell`; this
//! is its driver: the request, the users, the conversation with the helper.
//!
//! One calloop loop: the Wayland connection, and the helper's descriptor while a session lives.
//! Nothing else wakes it. The password lives in the field's `Secret`; sctk hands each typed key
//! as a `String` for a moment, which is unavoidable.
//!
//! Never:
//! - log or `Debug` anything of the request or of what the helper says (`log` takes fixed words);
//! - read stdin without a bound (`read_request`);
//! - start a thread or a timer.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::io::Read;

use alpheus_card::card::{FAILED, UNAVAILABLE};
use alpheus_card::field::{Action, Echo, Field, Key, Notice};
use alpheus_card::shell::{self, BodyKind, Driver, Next, OwnedView, Shell};
pub use alpheus_card::style::font_config;
use alpheus_common::polkit_request::{self, Request};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};

use crate::conversation::{Conversation, Event};
use crate::helper::HelperSession;
use crate::helper_protocol::HelperLine;
use crate::identities::{self, System};
use crate::labels;
use crate::log::log;

pub const EXIT_AUTHENTICATED: i32 = 0;
pub const EXIT_CANCELLED: i32 = 1;
pub const EXIT_FAILED: i32 = 2;
/// The most stdin is read for: far above the largest request `encode` writes.
pub const MAX_STDIN: usize = 64 * 1024;
/// The layer namespace of the card and its scrims.
const NAMESPACE: &str = "alpheus-polkit";

/// The request on `r`, at most `MAX_STDIN` bytes read; None when it is longer or does not decode.
pub fn read_request(r: &mut impl Read) -> Option<Request> {
    let mut bytes = Vec::new();
    r.take(MAX_STDIN as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX_STDIN {
        return None;
    }
    polkit_request::decode(&bytes).ok()
}

struct Polkit {
    /// The loop the helper's sources go on; set once the shell is connected.
    handle: Option<LoopHandle<'static, Shell<Polkit>>>,
    request: Request,
    users: Vec<String>,
    chosen: usize,
    conv: Conversation,
    /// The source of the current session's descriptor.
    token: Option<RegistrationToken>,
    /// PAM sent its own error line in this attempt: it is shown instead of `FAILED`.
    pam_error: bool,
}

impl Polkit {
    /// Closes the current helper session, if any, and its source.
    fn stop_session(&mut self) {
        if let (Some(token), Some(handle)) = (self.token.take(), &self.handle) {
            handle.remove(token);
        }
        self.conv.end();
    }

    fn unavailable(field: &mut Field) {
        field.notice(Notice::Error(UNAVAILABLE.to_string()));
    }

    /// A fresh conversation with the helper for the chosen user.
    fn start_session(&mut self, field: &mut Field) {
        self.stop_session();
        field.reset();
        self.pam_error = false;
        let Some(handle) = self.handle.clone() else { return Self::unavailable(field) };
        let Ok(session) = HelperSession::open(&self.request.helper, &self.users[self.chosen], &self.request.cookie) else {
            return Self::unavailable(field);
        };
        let Ok(fd) = session.read_fd().try_clone_to_owned() else {
            return Self::unavailable(field);
        };
        let generation = self.conv.begin(session);
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        let inserted = handle.insert_source(source, move |_, _, shell: &mut Shell<Polkit>| {
            let (keep, next) = shell.driver.on_helper(generation, &mut shell.field);
            shell.apply(next);
            Ok(if keep { PostAction::Continue } else { PostAction::Remove })
        });
        match inserted {
            Ok(token) => self.token = Some(token),
            Err(_) => {
                self.conv.end();
                Self::unavailable(field);
            }
        }
    }

    /// The helper of `generation` spoke. False when that source is to go: its session ended, or it
    /// is no longer the current one; with what the shell does next.
    fn on_helper(&mut self, generation: u64, field: &mut Field) -> (bool, Next) {
        let event = self.conv.read(generation);
        if matches!(event, Event::Stale) {
            return (false, Next::Stay);
        }
        self.conv.reap();
        let (lines, ended, restart) = match event {
            Event::Open(lines) => (lines, false, false),
            Event::Authenticated(lines) => (lines, true, false),
            Event::Failed { lines, restart } => (lines, true, restart),
            Event::Stale => return (false, Next::Stay),
        };
        // The session is already released: this source goes by returning false below, so its
        // token is forgotten now and a restart registers its own.
        if ended {
            self.token = None;
        }
        let mut next = Next::Redraw;
        for line in lines {
            match line {
                HelperLine::EchoOff(text) => field.ask(text, Echo::Hidden),
                HelperLine::EchoOn(text) => field.ask(text, Echo::Visible),
                HelperLine::Info(text) => field.notice(Notice::Info(text)),
                HelperLine::Error(text) => {
                    field.notice(Notice::Error(text));
                    self.pam_error = true;
                }
                HelperLine::Success => next = Next::Exit(EXIT_AUTHENTICATED),
                HelperLine::Failure => {
                    if !self.pam_error {
                        field.notice(Notice::Error(FAILED.to_string()));
                    }
                    field.reset();
                }
            }
        }
        // A helper that never asked would only fail again at once: wait for Enter.
        if restart {
            self.start_session(field);
        }
        (!ended, next)
    }
}

impl Driver for Polkit {
    fn view(&self, _: &Field) -> OwnedView {
        OwnedView {
            title: labels::TITLE.to_string(),
            message: self.request.message.clone(),
            users: self.users.clone(),
            chosen: self.chosen,
            kind: BodyKind::Field,
            keys: labels::keys(self.users.len()).to_string(),
        }
    }

    fn key(&mut self, key: &Key, field: &mut Field) -> Option<Next> {
        self.conv.reap();
        // No session (the helper was unreachable or failed without asking): Enter tries again.
        if !self.conv.is_live() && matches!(key, Key::Enter) {
            field.clear_notice();
            self.start_session(field);
            return Some(Next::Redraw);
        }
        None
    }

    fn action(&mut self, action: Action, field: &mut Field) -> Next {
        match action {
            // A new password is never asked here, so `Mismatch` cannot come.
            Action::None | Action::Mismatch => Next::Stay,
            Action::Redraw => Next::Redraw,
            Action::Cancel => Next::Exit(EXIT_CANCELLED),
            Action::NextUser => {
                self.chosen = (self.chosen + 1) % self.users.len();
                field.clear_notice();
                self.start_session(field);
                Next::Redraw
            }
            Action::Submit => {
                field.clear_notice();
                match self.conv.respond(field.secret()) {
                    Ok(()) => field.submitted(),
                    Err(_) => {
                        self.stop_session();
                        field.reset();
                        Self::unavailable(field);
                    }
                }
                Next::Redraw
            }
        }
    }
}

impl Drop for Polkit {
    fn drop(&mut self) {
        self.stop_session();
        self.conv.reap();
    }
}

/// Shows the card for `request` and returns the exit status (`EXIT_*`).
pub fn run(request: Request) -> i32 {
    // SAFETY: plain getuid.
    let me = unsafe { libc::getuid() };
    let Some(users) = identities::users(&request.identities, &System, me) else {
        log("no usable identity");
        return EXIT_CANCELLED;
    };
    let polkit = Polkit { handle: None, request, users, chosen: 0, conv: Conversation::default(), token: None, pam_error: false };
    let Ok((event_loop, mut shell)) = shell::connect(polkit, NAMESPACE) else {
        return EXIT_FAILED;
    };
    shell.driver.handle = Some(event_loop.handle());
    shell.show();
    let Shell { driver, field, .. } = &mut shell;
    driver.start_session(field);
    shell::run(event_loop, shell)
}

#[cfg(test)]
mod tests;
