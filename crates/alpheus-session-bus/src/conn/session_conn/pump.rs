//! What drives the connection: its fd, its deadline, the flush and the settle rounds that follow.

use super::{SETTLE_ROUNDS, SessionConn};
use crate::conn::bus_output::BusOutput;
use crate::wire::incoming::Incoming;
use alpheus_sources::session::centre::Centre;
use std::io;
use std::os::fd::OwnedFd;
use std::time::Instant;

impl<C: Centre> SessionConn<C> {
    /// What the bar must hear from the notifications server after a batch: its view when it
    /// changed, whether the bubbles moved. `closed`: the bus went, and the name with it.
    pub(super) fn notifications_output(&mut self, closed: bool) -> BusOutput {
        let Some(n) = self.notifications.as_mut() else { return BusOutput::default() };
        if closed {
            n.lost();
        }
        BusOutput { notifications: n.take_change(), bubbles: n.take_bubbles_change(), ..BusOutput::default() }
    }

    pub fn watch_fd(&mut self) -> io::Result<OwnedFd> {
        self.bus.watch_fd()
    }

    /// The fd is readable: everything queued is routed, then flushed.
    pub fn on_readable(&mut self) -> BusOutput {
        let incoming = self.bus.read();
        self.route(incoming)
    }

    /// The deadline timer fired (`now` is the instant calloop scheduled, possibly earlier than the
    /// real time): what already arrived is read first, so an answer waiting in the queue is never
    /// reported as a timeout; then the calls due by the real time are answered with Timeout, a
    /// burst of them costing one wake-up, and routed.
    pub fn on_deadline(&mut self, now: Instant) -> BusOutput {
        let mut incoming = self.bus.read();
        incoming.extend(self.bus.expire(Instant::now().max(now)));
        self.route(incoming)
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.bus.next_deadline()
    }

    pub fn pending(&self) -> usize {
        self.bus.pending()
    }

    /// Answers a flush drained that no routing has taken yet: after a burst past `SETTLE_ROUNDS`
    /// they wait with no fd event to announce them (`App::bus_sync` routes them from an idle).
    pub fn has_ready(&self) -> bool {
        self.bus.has_ready()
    }

    /// Whether a flush drained answers that no caller has routed yet (`take_deferred`).
    pub fn has_deferred(&self) -> bool {
        self.deferred != BusOutput::default()
    }

    pub fn take_deferred(&mut self) -> BusOutput {
        std::mem::take(&mut self.deferred)
    }

    pub(super) fn settle_deferred(&mut self) {
        let out = self.settled();
        self.deferred.merge(out);
    }

    /// Flushes, routes what the flush drained (bounded), and returns it with anything deferred.
    pub(super) fn settled(&mut self) -> BusOutput {
        let mut out = std::mem::take(&mut self.deferred);
        out.merge(self.settle());
        out
    }

    /// Flush, then route the answers the flush read into libdbus's queue (the fd no longer reads as
    /// ready for them), flushing again what that sends, `SETTLE_ROUNDS` times at most.
    fn settle(&mut self) -> BusOutput {
        let mut out = BusOutput::default();
        for _ in 0..SETTLE_ROUNDS {
            self.bus.flush();
            if !self.bus.has_ready() {
                return out;
            }
            let ready = self.bus.take_ready();
            out.merge(self.dispatch(ready));
        }
        self.bus.flush();
        out
    }

    /// Routes `incoming`, then flushes and routes what the flush drained.
    fn route(&mut self, incoming: Vec<Incoming>) -> BusOutput {
        let mut out = std::mem::take(&mut self.deferred);
        out.merge(self.dispatch(incoming));
        out.merge(self.settle());
        out
    }
}
