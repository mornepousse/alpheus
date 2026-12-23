//! What the notification server asks of whoever decides about a notification, as plain data and a
//! trait: the server on the bus is generic over it, and the centre that implements it links no bus.

use alpheus_vocab::vocab::{Incoming, NotifyView};
use std::time::Instant;

/// What the centre tells the wire to emit: `NotificationClosed(id, reason)` or `ActionInvoked(id, key)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wire {
    Closed(u32, u32),
    Invoked(u32, String),
}

/// The consumer of the server: what decides about a notification, and what the wire asks of it. The
/// daemon implements it with the notify feature's centre; the server is generic over it, so the
/// daemon reads its own type back (`Notifications::center`).
pub trait Centre: Send {
    /// What an act of the bar on the centre gives back (`Notifications::act`).
    type Effect: Into<Wire>;
    /// A `Notify` call decoded: the id to reply with, and what the call closed (a flood's critical).
    fn notify(&mut self, n: Incoming, now: Instant, at: u32) -> (u32, Vec<Wire>);
    /// A `CloseNotification` call: what it closed (nothing when the id is not a peer's).
    fn close(&mut self, id: u32, now: Instant) -> Vec<Wire>;
    /// The name is gone: no bubble, no timer.
    fn hide_all(&mut self);
    /// The bell's view, `serving` being whether the name is held.
    fn view(&self, serving: bool) -> NotifyView;
    /// The bubbles timed now have shown: they keep their expiry when pushed back.
    fn seen(&mut self);
    /// (id, revision, critical) of the bubbles to show.
    fn bubbles(&self) -> Vec<(u32, u32, bool)>;
    /// The earliest expiry (hidden bubbles included).
    fn next_expiry(&self) -> Option<Instant>;
}
