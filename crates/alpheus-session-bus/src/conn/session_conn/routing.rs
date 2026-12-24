//! Routing what the bus delivers: answers to whoever asked, signals to their client, calls served or refused.

use super::SessionConn;
use crate::codec;
use crate::codec::reply::Reply;
use crate::codec::signal::Signal;
use crate::conn::bus_output::BusOutput;
use crate::notify::notifications;
use crate::tray::router::Tray;
use crate::wire::Message;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::incoming::Incoming;
use crate::wire::messages::refusal;
use alpheus_sources::session::centre::Centre;
use std::time::Instant;

impl<C: Centre> SessionConn<C> {
    /// Routes `incoming` to its owners; sends what that makes, flushing nothing.
    pub(super) fn dispatch(&mut self, incoming: Vec<Incoming>) -> BusOutput {
        let mut out = BusOutput::default();
        for i in incoming {
            match i {
                Incoming::Answer { id, call, result } => {
                    let result = result.and_then(|m| codec::reply::reply(&call, &m));
                    out.merge(self.answer(id, result));
                }
                Incoming::Signal(m) => out.merge(self.signal(&m)),
                Incoming::MethodCall(m) => self.inbound_call(m),
                Incoming::Closed => {
                    out.redraw |= self.tray.as_mut().is_some_and(Tray::closed);
                    out.bus_closed = true;
                }
            }
        }
        if let Some(tray) = self.tray.as_mut() {
            out.merge(tray.batch_end(&mut self.bus));
        }
        // The media module's text: once per batch, only when what the bar shows changed; the bus
        // gone, the module goes with it.
        if let Some(m) = self.media.as_mut() {
            if out.bus_closed {
                out.media = Some(None);
            } else if let Some(view) = m.take_view_change() {
                out.media = Some(view);
            }
        }
        // The user manager's count: once per batch, when it changed; the bus gone, it is unknown.
        if let Some(f) = self.failed.as_mut() {
            if out.bus_closed {
                f.lost();
            }
            if let Some(count) = f.take_change() {
                out.user_units = Some(count);
            }
        }
        // The notifications server: once per batch, its view and bubbles when they changed; the
        // bus gone, the name goes with it (no bubble, no timer).
        let closed = out.bus_closed;
        out.merge(self.notifications_output(closed));
        out
    }

    fn answer(&mut self, id: CallId, result: Result<Reply, CallError>) -> BusOutput {
        if let Some(n) = self.notifications.as_mut().filter(|n| n.owns(id)) {
            n.answer(id, result);
            return BusOutput::default();
        }
        if let Some(a) = self.appearance.as_mut().filter(|a| a.owns(id)) {
            return BusOutput { appearance: a.answer(id, result), ..BusOutput::default() };
        }
        if let Some(f) = self.failed.as_mut().filter(|f| f.owns(id)) {
            f.answer(&mut self.bus, id, result);
            return BusOutput::default();
        }
        if let Some(m) = self.media.as_mut().filter(|m| m.owns(id)) {
            m.answer(&mut self.bus, id, result);
            return BusOutput::default();
        }
        match self.tray.as_mut() {
            Some(tray) => tray.answer(&mut self.bus, id, result),
            None => BusOutput::default(),
        }
    }

    fn signal(&mut self, m: &Message) -> BusOutput {
        let s = codec::signal::signal(m);
        if let Signal::ColorScheme(value) = &s {
            return BusOutput { appearance: self.appearance.as_mut().and_then(|a| a.changed(*value)), ..BusOutput::default() };
        }
        // NameAcquired / NameLost for org.freedesktop.Notifications; MPRIS names, Player properties
        // and Seeked; the user manager's: theirs, never the tray's.
        if self.notifications.as_mut().is_some_and(|n| n.signal(&s)) {
            return BusOutput::default();
        }
        if let Some(media) = self.media.as_mut()
            && media.signal(&mut self.bus, &s)
        {
            return BusOutput::default();
        }
        if let Some(failed) = self.failed.as_mut()
            && failed.signal(&mut self.bus, &s)
        {
            return BusOutput::default();
        }
        let sender = m.sender().map(|s| s.to_string()).unwrap_or_default();
        match self.tray.as_mut() {
            Some(tray) => tray.signal(&mut self.bus, &s, &sender),
            None => BusOutput::default(),
        }
    }

    /// The Notifications path is served while the name is held (and refused otherwise, as is any
    /// path we do not serve: the module off, no tray); its signals (NotificationClosed for a
    /// CloseNotification) leave right after the reply. Anything else goes to the tray's watcher,
    /// or is refused: never left unanswered.
    fn inbound_call(&mut self, m: Message) {
        if notifications::serves(&m) {
            let reply = match self.notifications.as_mut() {
                Some(n) => n.handle(&m, Instant::now(), notifications::minute_now),
                None => (!m.get_no_reply()).then(|| refusal(&m)),
            };
            if let Some(r) = reply {
                self.bus.send_message(r);
            }
            if let Some(n) = self.notifications.as_mut() {
                for s in n.take_effects() {
                    self.bus.send_message(s);
                }
            }
            return;
        }
        match self.tray.as_mut() {
            Some(tray) => tray.inbound_call(&mut self.bus, m),
            None => {
                if !m.get_no_reply() {
                    self.bus.send_message(refusal(&m));
                }
            }
        }
    }
}
