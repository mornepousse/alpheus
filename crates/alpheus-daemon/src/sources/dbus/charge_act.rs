//! The charge limit's acting connection: the only place alpheus sends `EnableChargeThreshold` to
//! UPower. Its own private connection to the system bus, opened (one blocking connect, as
//! Bluetooth's) when a call is made and closed once every call is answered; the thread that owns it
//! polls its socket beside the bus's, so the thread never waits on polkit. Every call is built in
//! ONE place (`message`), addressed to UPower's unique name (the one the read connection got from
//! `GetNameOwner`) with auto-start off, and its answer matched by reply serial; the read
//! connection (`upower.rs`) stays read only.
//!
//! libdbus 0.9's `Message` has no "allow interactive authorization" flag: on a policy that asks for
//! authentication UPower refuses, and the call is logged as refused; the default policy of
//! `org.freedesktop.UPower.enable-charging-limit` is `allow_active: yes`.
//!
//! Never:
//! - send anything but `EnableChargeThreshold`, or build it anywhere but in `message`
//!   (`the_charge_limit_connection_sends_only_enable_charge_threshold`, whose counts pin the one
//!   `new_method_call`, the one `.send(` and the one `set_auto_start(false)`);
//! - send it from another file (`enable_charge_threshold_is_sent_from_charge_act_alone`);
//! - exist without a call in flight: no connection, no fd to poll, at rest;
//! - panic or name a path in a log (`the_charge_limit_d_bus_files_have_no_panicking_path`,
//!   `the_charge_limit_logs_fixed_words`).
//!
//! See: docs/superpowers/specs/2026-12-07-charge-limit-design.md ("How it is built"),
//! docs/decisions.md (the charge limit entry).

use super::tap::Wake;
use dbus::Message;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::strings::{BusName, Interface, Member, Path};
use std::io;
use std::os::fd::RawFd;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const DEVICE: &str = "org.freedesktop.UPower.Device";
const LOCAL: &str = "org.freedesktop.DBus.Local";

/// What the session asks of the acting connection (the fake in `fake.rs` records it).
pub trait ChargeAct {
    /// Opens the connection if closed and posts one `EnableChargeThreshold(enable)` per path, to `owner`.
    /// Err: the connection or a message could not be made (the keeper is told `answered(false)`).
    fn send(&mut self, owner: &str, paths: &[String], enable: bool) -> io::Result<()>;
    /// Reads without waiting: Some(outcome) once every call is answered (Err: the first error, as a fixed word),
    /// and the connection is then closed. None: still waiting, or nothing in flight.
    fn answer(&mut self) -> Option<io::Result<()>>;
    /// Drops any call in flight and closes the connection (a new UPower owner, the session ending).
    fn close(&mut self);
}

/// The open connection, the serials of the calls not yet answered, and the first error.
struct Open {
    channel: Channel,
    serials: Vec<u32>,
    refused: bool,
}

pub struct DbusChargeAct {
    open: Mutex<Option<Open>>,
    /// Tests: a private bus instead of the system bus.
    address: Option<String>,
}

impl DbusChargeAct {
    /// No connection: nothing is opened before the first `send`.
    pub fn new() -> DbusChargeAct {
        DbusChargeAct { open: Mutex::new(None), address: None }
    }

    /// The same on the bus at `address` (tests: a private bus).
    pub fn at(address: &str) -> DbusChargeAct {
        DbusChargeAct { open: Mutex::new(None), address: Some(address.to_string()) }
    }

    fn connect(&self) -> io::Result<Channel> {
        let mut channel = match &self.address {
            Some(a) => {
                let mut c = Channel::open_private(a).map_err(failed)?;
                c.register().map_err(failed)?;
                c
            }
            None => Channel::get_private(BusType::System).map_err(failed)?,
        };
        channel.set_watch_enabled(true);
        Ok(channel)
    }
}

impl Default for DbusChargeAct {
    fn default() -> Self {
        DbusChargeAct::new()
    }
}

/// The only place a message leaves; Some(its serial) once libdbus queued it.
fn post(channel: &Channel, m: Message) -> Option<u32> {
    channel.send(m).ok()
}

impl ChargeAct for Arc<DbusChargeAct> {
    fn send(&mut self, owner: &str, paths: &[String], enable: bool) -> io::Result<()> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        // A call is built before any connection is made: a bad path never opens one.
        let messages: Option<Vec<Message>> = paths.iter().map(|p| message(owner, p, enable)).collect();
        let messages = messages.filter(|m| !m.is_empty()).ok_or_else(|| io::Error::other("invalid call"))?;
        // A call still in flight is dropped: the keeper never sends two at once.
        *open = None;
        let channel = self.connect()?;
        let mut serials = Vec::with_capacity(messages.len());
        for m in messages {
            serials.push(post(&channel, m).ok_or_else(|| io::Error::other("not sent"))?);
        }
        channel.flush();
        *open = Some(Open { channel, serials, refused: false });
        Ok(())
    }

    fn answer(&mut self) -> Option<io::Result<()>> {
        let mut guard = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let open = guard.as_mut()?;
        let mut lost = open.channel.read_write(Some(Duration::ZERO)).is_err();
        while let Some(m) = open.channel.pop_message() {
            match m.msg_type() {
                MessageType::MethodReturn | MessageType::Error => {
                    if let Some(i) = m.get_reply_serial().and_then(|s| open.serials.iter().position(|x| *x == s)) {
                        open.serials.swap_remove(i);
                        open.refused |= m.msg_type() == MessageType::Error;
                    }
                }
                MessageType::Signal if m.interface().is_some_and(|i| &*i == LOCAL) => lost = true,
                _ => {}
            }
        }
        lost |= !open.channel.is_connected();
        if open.serials.is_empty() || lost {
            let refused = open.refused || !open.serials.is_empty();
            *guard = None;
            return Some(if refused { Err(io::Error::other("refused")) } else { Ok(()) });
        }
        None
    }

    fn close(&mut self) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Wake for DbusChargeAct {
    fn wake_fd(&self) -> Option<RawFd> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|o| o.channel.watch().fd)
    }

    fn drain(&self) {}
}

/// `EnableChargeThreshold(enable)` to `owner`, UPower's unique name, on the battery at `path`.
/// None: libdbus refused a name or a path (each is checked first: dbus-rs's `From<&str>`
/// conversions panic on an invalid one). Auto-start off: no call starts UPower.
pub fn message(owner: &str, path: &str, enable: bool) -> Option<Message> {
    let destination = BusName::new(owner).ok()?;
    let path = Path::new(path).ok()?;
    let (interface, member) = (Interface::new(DEVICE).ok()?, Member::new("EnableChargeThreshold").ok()?);
    let mut m = Message::new_method_call(destination, path, interface, member).ok()?.append1(enable);
    m.set_auto_start(false);
    Some(m)
}

/// A connection error as an io::Error naming it.
fn failed(e: dbus::Error) -> io::Error {
    io::Error::other(e.name().unwrap_or("org.freedesktop.DBus.Error.Failed").to_string())
}

#[cfg(test)]
mod tests;
