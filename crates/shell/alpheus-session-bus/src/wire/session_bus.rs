//! The tray's connection to the session bus, never blocking after the connect.
//!
//! It is dbus-rs, libdbus's low-level
//! `Channel`: calls are sent and
//! remembered by serial, answers matched when they arrive, each call gives
//! up after `TIMEOUT` (`expire`, driven by a `DeadlineTimer` armed only
//! while something is pending). Every call is a typed `Call` from the
//! allowlist, built in ONE place, `message`, with auto-start off:
//! nothing outside the list can reach an application, and no call can
//! start a service.
//!
//! Never:
//! - block after the connect: a call is sent, remembered by its serial and given up on at its
//!   deadline, so one slow application cannot stop the bar;
//! - keep a timer at rest: the expiry timer is armed only while a call is pending
//!   (`nothing_resident_while_the_launcher_is_closed`);
//! - leave an answer waiting: what a settle round drained is routed from one idle read
//!   (`answers_left_by_the_settle_rounds_are_routed_from_an_idle`), and a closed link is never
//!   reconnected (docs/decisions.md, "A closed session bus is never reconnected").
//!
//! See: docs/features/tray.md ("How it is built"), docs/ARCHITECTURE.md ("Threads").

use crate::wire::Message;
use crate::wire::address::session_with;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::call::{Call, DBUS};
use crate::wire::incoming::Incoming;
use crate::wire::messages::message;
use crate::wire::outbox::Outbox;
use dbus::channel::Channel;
use dbus::message::MessageType;
use std::collections::BTreeMap;
use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::time::{Duration, Instant};

pub const TIMEOUT: Duration = Duration::from_secs(2);

pub struct SessionBus {
    channel: Channel,
    pending: BTreeMap<u32, (Call, Instant)>,
    /// Serials for calls libdbus could not queue (out of memory): counted
    /// down from u32::MAX, far from libdbus's own, so they time out normally.
    lost: u32,
    closed: bool,
    /// Answers `read` must deliver before anything else: a call made after the bus already closed
    /// (`Outbox::call` on a closed `SessionBus`) is answered Disconnected here, at once, with no
    /// pending entry and so no deadline timer.
    ready: Vec<Incoming>,
}

impl SessionBus {
    /// The session bus, never autolaunched: $DBUS_SESSION_BUS_ADDRESS (unless
    /// it names `autolaunch:`), else unix:path=$XDG_RUNTIME_DIR/bus if it exists, else Err(NotFound).
    /// Blocking connect + Hello, once. Retries the runtime socket once if libdbus rejects the
    /// variable's address (`session_with`).
    pub fn session() -> io::Result<SessionBus> {
        session_with(|k| std::env::var_os(k), |p| p.exists(), SessionBus::at)
    }

    /// The bus at `address` (tests: a PrivateBus).
    pub fn at(address: &str) -> io::Result<SessionBus> {
        let failed = |e: dbus::Error| io::Error::other(format!("{}: {}", e.name().unwrap_or(""), e.message().unwrap_or("")));
        let mut channel = Channel::open_private(address).map_err(failed)?;
        channel.register().map_err(failed)?;
        channel.set_watch_enabled(true);
        Ok(SessionBus { channel, pending: BTreeMap::new(), lost: u32::MAX, closed: false, ready: Vec::new() })
    }

    pub fn unique_name(&self) -> &str {
        self.channel.unique_name().unwrap_or("")
    }

    /// A CLOEXEC duplicate of the connection's fd, for a calloop Generic source (READ, level).
    pub fn watch_fd(&mut self) -> io::Result<OwnedFd> {
        let fd = self.channel.watch().fd;
        // SAFETY: `fd` is libdbus's socket, open as long as `self.channel`
        // lives; it is only borrowed for the duplication (F_DUPFD_CLOEXEC).
        unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()
    }

    /// Reads without blocking (read_write(Some(0))) and drains every queued message; answers are
    /// matched by reply serial (a late answer, its call already expired, is dropped). What an earlier
    /// `flush` already drained comes first.
    pub fn read(&mut self) -> Vec<Incoming> {
        let mut out = std::mem::take(&mut self.ready);
        if self.closed {
            return out;
        }
        let lost = self.channel.read_write(Some(Duration::ZERO)).is_err();
        self.drain(&mut out, lost);
        out
    }

    /// Pops every message libdbus holds into `out`, answers matched to their call; a lost or
    /// disconnected connection ends in `Closed`, every pending call answered Disconnected first.
    fn drain(&mut self, out: &mut Vec<Incoming>, mut lost: bool) {
        while let Some(m) = self.channel.pop_message() {
            match m.msg_type() {
                MessageType::MethodReturn | MessageType::Error => {
                    if let Some((serial, call)) = answered(&mut self.pending, &m) {
                        out.push(Incoming::Answer { id: CallId(serial), call, result: Ok(m) });
                    }
                }
                MessageType::Signal if m.interface().is_some_and(|i| &*i == "org.freedesktop.DBus.Local") => lost = true,
                MessageType::Signal => out.push(Incoming::Signal(m)),
                MessageType::MethodCall => out.push(Incoming::MethodCall(m)),
            }
        }
        if lost || !self.channel.is_connected() {
            self.closed = true;
            for (serial, (call, _)) in std::mem::take(&mut self.pending) {
                out.push(Incoming::Answer { id: CallId(serial), call, result: Err(CallError::Disconnected) });
            }
            out.push(Incoming::Closed);
        }
    }

    /// What `flush` (or a call on a closed bus) left for delivery: taken, in arrival order.
    pub fn take_ready(&mut self) -> Vec<Incoming> {
        std::mem::take(&mut self.ready)
    }

    pub fn has_ready(&self) -> bool {
        !self.ready.is_empty()
    }

    /// Every pending call whose deadline is ≤ now, as Answer { result: Err(Timeout) }.
    pub fn expire(&mut self, now: Instant) -> Vec<Incoming> {
        let due: Vec<u32> = self.pending.iter().filter(|(_, (_, deadline))| *deadline <= now).map(|(s, _)| *s).collect();
        due.into_iter()
            .filter_map(|s| {
                self.pending.remove(&s).map(|(call, _)| Incoming::Answer { id: CallId(s), call, result: Err(CallError::Timeout) })
            })
            .collect()
    }

    /// The earliest pending deadline; None when nothing is pending.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.values().map(|(_, deadline)| *deadline).min()
    }

    /// Sends a reply, an error or a signal built elsewhere (watcher, router) — never a method call:
    /// those go through `call`/`send`, which track or wave off a reply as the call needs.
    pub fn send_message(&mut self, m: Message) {
        debug_assert_ne!(m.msg_type(), MessageType::MethodCall, "send_message is for replies, errors and signals, not calls");
        let _ = self.channel.send(m);
    }

    /// Writes libdbus's outgoing queue, blocking until it is written. Only the
    /// bus daemon reads this socket — an application that never reads cannot
    /// make it wait (the daemon queues for it, up to its own limits, then
    /// answers with an error) — and the daemon reads its clients promptly; a
    /// stopped daemon would stall the bar here, the same acceptance as the
    /// blocking connect. Calls are small; a burst of
    /// them fits the socket buffer, so this returns at once in practice.
    ///
    /// With messages queued, libdbus's flush also reads the socket (DO_READING): whatever arrives
    /// is then in its queue while the fd, level-triggered, no longer reads as ready — so it is
    /// drained here into `ready` (`take_ready`), never left behind to be reported as a timeout.
    pub fn flush(&mut self) {
        if self.closed {
            return;
        }
        self.channel.flush();
        let mut drained = Vec::new();
        self.drain(&mut drained, false);
        self.ready.extend(drained);
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }
}

impl Outbox for SessionBus {
    fn call(&mut self, call: Call) -> CallId {
        if self.closed {
            // No socket left to send on: answered at once, never pending, so no deadline timer
            // ever arms for it (`expire`/`next_deadline` never see this id).
            self.lost -= 1;
            let id = CallId(self.lost);
            self.ready.push(Incoming::Answer { id, call, result: Err(CallError::Disconnected) });
            return id;
        }
        let serial = self.channel.send(message(&call)).unwrap_or_else(|()| {
            self.lost -= 1;
            self.lost
        });
        self.pending.insert(serial, (call, Instant::now() + TIMEOUT));
        CallId(serial)
    }

    fn send(&mut self, call: Call) {
        let mut m = message(&call);
        m.set_no_reply(true);
        let _ = self.channel.send(m);
    }
}

/// The pending call `m` answers, settled. A call to the bus driver is answered by the bus driver
/// alone: a peer can send a reply with the right serial, which leaves the call pending.
pub(super) fn answered(pending: &mut BTreeMap<u32, (Call, Instant)>, m: &Message) -> Option<(u32, Call)> {
    let serial = m.get_reply_serial()?;
    let (call, _) = pending.get(&serial)?;
    if call.target().0 == DBUS && !m.sender().is_some_and(|s| &*s == DBUS) {
        return None;
    }
    pending.remove(&serial).map(|(call, _)| (serial, call))
}
