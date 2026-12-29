//! The system bus through dbus-rs, the only file of the daemon that knows the D-Bus library.
//!
//! It is the `dbus` crate over libdbus, its
//! blocking `Channel`; guarded by tests/guardrails.rs. One connection, on the D-Bus thread, and
//! no thread of its own (libdbus has none): a method call waits for its
//! reply at most `TIMEOUT`, `next_signal` sleeps on the socket with no
//! timeout at all — nothing wakes the thread while the bus is quiet.
//! Replies are read in place with libdbus's iterators: a type the bar
//! doesn't read is skipped, never decoded.
//!
//! Never:
//! - let the library out of this file: `d_bus_is_confined_to_sources_and_read_only` names the six
//!   files that may know it, and this is the only reader among them;
//! - build a call outside `Method`: every one goes through `message` and `call`, which the counts
//!   of that guardrail pin (one `send_with_reply_and_block`, one `new_method_call`, one `.send(`,
//!   one `.error(`);
//! - hear a signal that has a destination: only a broadcast, which a rule matched, is read
//!   (`broadcast`; docs/decisions.md, "A system-bus signal is heard only when it is a broadcast");
//! - request a name, add a match rule outside the pinned list, or serve a method: the daemon is a
//!   client here, and the one reply it builds is the refusal of a call to the bar.
//!
//! See: docs/ARCHITECTURE.md ("Sources: what feeds the loop"), docs/features/quick-settings.md
//! (what the panel reads through this), docs/features/failed.md.

use crate::wire::dbusrs_bus::errors::call_error;
use crate::wire::dbusrs_bus::errors::error;
use crate::wire::dbusrs_bus::errors::unexpected;
use crate::wire::dbusrs_bus::messages::broadcast;
use crate::wire::dbusrs_bus::messages::message;
use crate::wire::dbusrs_bus::messages::refusal;
use crate::wire::dbusrs_bus::messages::signal;
use crate::wire::dbusrs_bus::method::Method;
use crate::wire::dbusrs_bus::replies::get_all_reply;
use crate::wire::dbusrs_bus::replies::objects_reply;
use crate::wire::dbusrs_bus::replies::paths_reply;
use crate::wire::dbusrs_bus::replies::settings_reply;
use crate::wire::dbusrs_bus::replies::u32_reply;
use crate::wire::dbusrs_bus::rules::LOGIN1_RULE;
use crate::wire::dbusrs_bus::rules::MATCH_RULES;

pub mod errors;
pub mod messages;
pub mod method;
pub mod replies;
pub mod rules;

use crate::wire::objects::Objects;

use crate::battery::upower::PATH as UPOWER_PATH;
use crate::machine::units;
use crate::nm::network;
use crate::nm::wifi;
use crate::session::taps::wake::Wake;
use crate::wire::bus::Bus;
use crate::wire::domain::Domain;
use crate::wire::names::BUS_DRIVER;
use crate::wire::names::BUS_DRIVER_PATH;
use crate::wire::names::UPOWER;
use crate::wire::props::Props;
use crate::wire::signal::Signal;
use alpheus_sources::network::saved::Saved;
use dbus::Message;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use std::io;
use std::os::fd::RawFd;
use std::sync::Arc;
use std::time::Duration;

/// A service that doesn't answer blocks this thread at most this long.
pub const TIMEOUT: Duration = Duration::from_secs(2);

pub struct DbusRsBus {
    channel: Channel,
    /// The quick panel's taps, polled beside the bus's socket (`waking`); none: libdbus sleeps alone.
    wakes: Vec<Arc<dyn Wake>>,
    /// The bus's socket then each tap's, as `next_signal` polls them (one buffer, kept).
    fds: Vec<libc::pollfd>,
}

impl DbusRsBus {
    /// The system bus — libdbus reads `$DBUS_SYSTEM_BUS_ADDRESS`, else the
    /// standard socket — subscribed to the signals of `domains` only.
    pub fn system(domains: &[Domain]) -> io::Result<DbusRsBus> {
        Self::subscribe(Channel::get_private(BusType::System).map_err(error)?, domains)
    }

    /// The bus at `address` (tests: a private dbus-daemon).
    pub fn at(address: &str, domains: &[Domain]) -> io::Result<DbusRsBus> {
        let mut channel = Channel::open_private(address).map_err(error)?;
        channel.register().map_err(error)?;
        Self::subscribe(channel, domains)
    }

    /// Also wakes on `tap`'s word: `next_signal` then polls the bus's socket
    /// and every tap's together and returns `Signal::poke()` when the loop asks. A tap without its
    /// socket pair changes nothing.
    pub fn waking(mut self, tap: Arc<impl Wake + 'static>) -> DbusRsBus {
        if tap.wake_fd().is_some() {
            self.channel.set_watch_enabled(true);
            self.wakes.push(tap);
        }
        self
    }

    /// Also polls `tap`'s fd, which it may not have yet (the charge limit's acting connection has
    /// one only while a call is in flight): the bus's watch is always on, and `next_signal`
    /// asks the fd at each wait.
    pub fn waking_later(mut self, tap: Arc<impl Wake + 'static>) -> DbusRsBus {
        self.channel.set_watch_enabled(true);
        self.wakes.push(tap);
        self
    }

    /// Connecting and `Hello` are blocking (libdbus's own deadlines); then
    /// the match rules, each with `TIMEOUT`.
    fn subscribe(channel: Channel, domains: &[Domain]) -> io::Result<DbusRsBus> {
        let bus = DbusRsBus { channel, wakes: Vec::new(), fds: Vec::new() };
        for (_, rule) in MATCH_RULES.iter().filter(|(d, _)| domains.contains(d)) {
            bus.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::AddMatch, Some(rule))?;
        }
        // Not tied to one Domain: a resume re-reads every domain in `domains`.
        if !domains.is_empty() {
            bus.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::AddMatch, Some(LOGIN1_RULE))?;
        }
        Ok(bus)
    }

    /// This connection's unique name on the bus.
    // Test-only: used by `tests/dbus_private_bus.rs` to address a call at
    // the bar itself (a call it must refuse). No production code reads it.
    #[doc(hidden)]
    pub fn unique_name(&self) -> &str {
        self.channel.unique_name().unwrap_or("")
    }

    /// For tests only: the connection's socket, which the private bus test
    /// checks is close-on-exec (libdbus opens it with SOCK_CLOEXEC).
    // Test-only: see above.
    #[doc(hidden)]
    pub fn socket_fd(&mut self) -> RawFd {
        self.channel.set_watch_enabled(true);
        let fd = self.channel.watch().fd;
        // `waking`'s poll needs the watch: left on with a tap.
        if self.wakes.is_empty() {
            self.channel.set_watch_enabled(false);
        }
        fd
    }

    /// The only way out of this file: a `Method`, never a free method name.
    fn call(&self, destination: &str, path: &str, m: Method, arg: Option<&str>) -> io::Result<Message> {
        self.channel
            .send_with_reply_and_block(message(destination, path, m, arg)?, TIMEOUT)
            .map_err(|e| call_error(e, self.channel.is_connected()))
    }
}

impl Bus for DbusRsBus {
    fn owner(&mut self, service: &str) -> io::Result<Option<String>> {
        match self.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::GetNameOwner, Some(service)) {
            Ok(m) => m.read1::<&str>().map(|s| Some(s.to_string())).map_err(|e| unexpected(&e.to_string())),
            // NameHasNoOwner: nobody runs it — and asking the bus driver
            // never starts it.
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn start_upower(&mut self) -> io::Result<()> {
        self.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::StartServiceByName, Some(UPOWER)).map(|_| ())
    }

    fn get_all(&mut self, destination: &str, path: &str, interface: &str) -> io::Result<Props> {
        get_all_reply(&self.call(destination, path, Method::GetAll, Some(interface))?)
    }

    fn managed_objects(&mut self, destination: &str) -> io::Result<Objects> {
        objects_reply(&self.call(destination, "/", Method::GetManagedObjects, None)?)
    }

    fn enumerate_devices(&mut self, destination: &str) -> io::Result<Vec<String>> {
        paths_reply(&self.call(destination, UPOWER_PATH, Method::EnumerateDevices, None)?)
    }

    fn get_u32(&mut self, destination: &str, path: &str, interface: &str, property: &str) -> io::Result<u32> {
        if interface != units::MANAGER {
            return Err(io::Error::other("Get: systemd's NFailedUnits only"));
        }
        u32_reply(&self.call(destination, path, Method::Get, Some(property))?)
    }

    fn subscribe_units(&mut self, destination: &str) -> io::Result<()> {
        self.call(destination, units::PATH, Method::Subscribe, None).map(|_| ())
    }

    fn get_devices(&mut self, destination: &str) -> io::Result<Vec<String>> {
        paths_reply(&self.call(destination, network::PATH, Method::GetDevices, None)?)
    }

    fn list_connections(&mut self, destination: &str) -> io::Result<Vec<String>> {
        paths_reply(&self.call(destination, wifi::SETTINGS_PATH, Method::ListConnections, None)?)
    }

    fn get_settings(&mut self, destination: &str, path: &str) -> io::Result<Option<Saved>> {
        settings_reply(&self.call(destination, path, Method::GetSettings, None)?)
    }

    fn match_rule(&mut self, rule: &str, add: bool) -> io::Result<()> {
        let m = if add { Method::AddMatch } else { Method::RemoveMatch };
        self.call(BUS_DRIVER, BUS_DRIVER_PATH, m, Some(rule)).map(|_| ())
    }

    fn next_signal(&mut self) -> io::Result<Signal> {
        let closed = || io::Error::new(io::ErrorKind::UnexpectedEof, "system bus closed");
        loop {
            while let Some(m) = self.channel.pop_message() {
                match m.msg_type() {
                    MessageType::Signal if m.interface().is_some_and(|i| &*i == "org.freedesktop.DBus.Local") => {
                        return Err(closed());
                    }
                    MessageType::Signal if !broadcast(&m) => {}
                    MessageType::Signal => return Ok(signal(&m)),
                    // Refused at once, never left queued (the queue would only grow).
                    MessageType::MethodCall if !m.get_no_reply() => {
                        let _ = self.channel.send(refusal(&m));
                    }
                    // A late reply (its call already timed out): dropped.
                    _ => {}
                }
            }
            if self.wakes.is_empty() {
                // None: asleep on the socket until the bus sends something.
                if self.channel.read_write(None).is_err() || !self.channel.is_connected() {
                    return Err(closed());
                }
                continue;
            }
            // Asleep on every socket: the bus's, and each quick panel tap's (no timeout: nothing
            // wakes the thread at rest). Then whatever the bus sent is read without waiting
            // (`read_write(0)`), and a word from the loop comes first.
            let w = self.channel.watch();
            let events = libc::POLLIN | if w.write { libc::POLLOUT } else { 0 };
            self.fds.clear();
            self.fds.push(libc::pollfd { fd: w.fd, events, revents: 0 });
            // A tap without an fd (yet) keeps its slot with fd -1, which `poll` ignores.
            self.fds.extend(self.wakes.iter().map(|t| libc::pollfd { fd: t.wake_fd().unwrap_or(-1), events: libc::POLLIN, revents: 0 }));
            alpheus_base::sys::calls::poll(&mut self.fds, -1)?;
            if self.channel.read_write(Some(Duration::ZERO)).is_err() || !self.channel.is_connected() {
                return Err(closed());
            }
            let mut poked = false;
            for (slot, tap) in self.fds[1..].iter().zip(&self.wakes) {
                if slot.revents & libc::POLLIN != 0 {
                    tap.drain();
                    poked = true;
                }
            }
            if poked {
                return Ok(Signal::poke());
            }
        }
    }
}

#[cfg(test)]
mod tests;
