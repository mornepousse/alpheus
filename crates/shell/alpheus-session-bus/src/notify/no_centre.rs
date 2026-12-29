//! `NoCentre`, the notification centre of a connection that serves none.

use alpheus_sources::session::centre::Centre;
use alpheus_sources::session::wire::Wire;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Instant;

/// The centre of a connection that serves no notifications: it has no value, so such a connection
/// cannot start the server.
pub enum NoCentre {}

impl Centre for NoCentre {
    type Effect = Wire;

    fn notify(&mut self, _: Incoming, _: Instant, _: u32) -> (u32, Vec<Wire>) {
        match *self {}
    }

    fn close(&mut self, _: u32, _: Instant) -> Vec<Wire> {
        match *self {}
    }

    fn hide_all(&mut self) {
        match *self {}
    }

    fn view(&self, _: bool) -> NotifyView {
        match *self {}
    }

    fn seen(&mut self) {
        match *self {}
    }

    fn bubbles(&self) -> Vec<(u32, u32, bool)> {
        match *self {}
    }

    fn next_expiry(&self) -> Option<Instant> {
        match *self {}
    }
}
