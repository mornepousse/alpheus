//! Which helper session is current, and what a readable helper means for it.
//!
//! Pure bookkeeping over `HelperSession`, no event loop: the caller registers each session's
//! descriptor under the generation `begin` returned, and every callback comes back through `read`
//! with that generation. A callback of a session that is no longer the current one is `Stale`
//! (its source is to be removed), so an orphan descriptor can never be read for another session
//! nor spin the loop. A session that ends (`SUCCESS`, `FAILURE`) is released at once, before the
//! caller decides to start another.
//!
//! Never:
//! - keep an ended session: the restart after a failure installs a new one, which must survive;
//! - kill a setuid helper: its child is reaped when it has ended on its own (`helper::reap`).
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md (Decision 9).

use std::process::Child;

use crate::helper::{HelperSession, reap};
use crate::helper_protocol::HelperLine;

/// What a readable helper turned out to be.
#[derive(PartialEq, Eq)]
pub enum Event {
    /// Not the current session (or none): remove the source.
    Stale,
    /// The conversation goes on.
    Open(Vec<HelperLine>),
    /// `SUCCESS`: the session is released.
    Authenticated(Vec<HelperLine>),
    /// `FAILURE`: the session is released. `restart`: it asked at least one question, so a new
    /// session may start at once; otherwise it would only fail again, and the card waits for Enter.
    Failed { lines: Vec<HelperLine>, restart: bool },
}

#[derive(Default)]
pub struct Conversation {
    session: Option<HelperSession>,
    generation: u64,
    children: Vec<Child>,
}

impl Conversation {
    /// Makes `session` the current one, releasing the previous; returns its generation.
    pub fn begin(&mut self, session: HelperSession) -> u64 {
        self.end();
        self.generation += 1;
        self.session = Some(session);
        self.generation
    }

    /// Releases the current session, if any.
    pub fn end(&mut self) {
        if let Some(child) = self.session.take().and_then(HelperSession::release) {
            self.children.push(child);
        }
    }

    pub fn is_live(&self) -> bool {
        self.session.is_some()
    }

    /// Sends an answer to the current session.
    pub fn respond(&mut self, secret: &[u8]) -> std::io::Result<()> {
        match &mut self.session {
            Some(s) => s.respond(secret),
            None => Err(std::io::Error::from(std::io::ErrorKind::NotConnected)),
        }
    }

    /// Reads what the helper of `generation` said.
    pub fn read(&mut self, generation: u64) -> Event {
        if generation != self.generation {
            return Event::Stale;
        }
        let Some(session) = self.session.as_mut() else { return Event::Stale };
        let lines = session.read_available();
        let asked = session.asked();
        // The helper's verdict is always the last line (`read_available` cuts after it).
        match lines.last() {
            Some(HelperLine::Success) => {
                self.end();
                Event::Authenticated(lines)
            }
            Some(HelperLine::Failure) => {
                self.end();
                Event::Failed { lines, restart: asked }
            }
            _ => Event::Open(lines),
        }
    }

    /// Reaps helpers that ended since; call on later events.
    pub fn reap(&mut self) {
        reap(&mut self.children);
    }
}

#[cfg(test)]
mod tests;
