//! The prompt program's driver: one request in, the card shown, the helper's answer out.
//!
//! It reads one request on stdin, shows the card over a dimmed screen, talks to
//! polkit's helper and exits with what happened. The card on screen is `alpheus_card::screen::shell`; this
//! is its driver: the request, the users, the conversation with the helper.
//!
//! One calloop loop: the Wayland connection, the helper's descriptor while a session lives, and
//! the card's turn while another alpheus card is up (`alpheus_card::screen::turn`). Nothing else wakes it. The password lives in the field's `Secret`; sctk hands each typed key
//! as a `String` for a moment, which is unavoidable.
//!
//! Never:
//! - log or `Debug` anything of the request or of what the helper says (`log` takes fixed words);
//! - read stdin without a bound (`read_request`);
//! - start a thread or a timer (but `ask_turn`'s waiter, which ends with the wait).
//!
//! See: docs/features/polkit.md.

use alpheus_card::card::body::Body;
use alpheus_card::card::view::{FAILED, UNAVAILABLE, View};
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::input::field::echo::Echo;
use alpheus_card::input::field::notice::Notice;
use alpheus_card::input::key::Key;
pub use alpheus_card::paint::style::font_config;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::shell::Shell;
use alpheus_card::screen::turn::Turn;
use alpheus_common::polkit_request::request::Request;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};

use crate::card::labels;
use crate::helper::conversation::Conversation;
use crate::helper::event::Event;
use crate::helper::line::HelperLine;
use crate::helper::session::HelperSession;

pub const EXIT_AUTHENTICATED: i32 = 0;
pub const EXIT_CANCELLED: i32 = 1;
pub const EXIT_FAILED: i32 = 2;

struct Polkit {
    /// The loop the helper's sources go on; set once the shell is connected.
    handle: Option<LoopHandle<'static, Shell<Polkit>>>,
    /// Held while the card is up: no other alpheus card shows meanwhile.
    turn: Option<Turn>,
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
        if let Ok(token) = inserted {
            self.token = Some(token);
        } else {
            self.conv.end();
            Self::unavailable(field);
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
    fn view<'a>(&'a self, field: &'a Field) -> View<'a> {
        View {
            title: labels::TITLE,
            message: &self.request.message,
            users: &self.users,
            chosen: self.chosen,
            notice: field.notice_ref(),
            body: Body::Field(field.view()),
            keys: labels::keys(self.users.len()),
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
                if self.conv.respond(field.secret()).is_ok() {
                    field.submitted();
                } else {
                    self.stop_session();
                    field.reset();
                    Self::unavailable(field);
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

pub mod app;

#[cfg(test)]
mod tests;
