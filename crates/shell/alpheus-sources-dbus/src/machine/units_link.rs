//! `UnitsLink`, one session's subscription to systemd's manager and its piggyback reads.

use crate::machine::units::should_piggyback;
use crate::machine::units_options::UnitsOptions;

use crate::wire::bus::Bus;

use crate::wire::names::SYSTEMD1;
use alpheus_base::log::write as log;
use std::io;
use std::time::Instant;

/// What a session keeps about the count: when it was last read and whether systemd has been told
/// to send its signals.
#[derive(Debug)]
pub struct UnitsLink {
    opts: UnitsOptions,
    last: Option<Instant>,
    sub: Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sub {
    /// Not sent for this owner yet.
    Unsent,
    /// Sent and accepted.
    Done,
    /// Sent and refused or timed out: not asked again for this owner.
    Refused,
}

impl UnitsLink {
    pub fn new(opts: UnitsOptions) -> UnitsLink {
        UnitsLink { opts, last: None, sub: Sub::Unsent }
    }

    /// The count was just read (`count`: None when nobody owns systemd1) at `now`: remembered, and
    /// `Subscribe` sent when it is wanted, the owner is there and it has not been for this owner.
    /// Err: the bus went away.
    pub fn read_done(&mut self, bus: &mut dyn Bus, count: Option<u32>, now: Instant) -> io::Result<()> {
        self.last = Some(now);
        if count.is_none() || !self.opts.subscribe || self.sub != Sub::Unsent {
            return Ok(());
        }
        let Some(owner) = bus.owner(SYSTEMD1)? else { return Ok(()) };
        match bus.subscribe_units(&owner) {
            Ok(()) => self.sub = Sub::Done,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Err(e),
            // A `daemon-reexec` keeps our subscription: the second `Subscribe` is told so.
            Err(e) if e.to_string().starts_with("org.freedesktop.systemd1.AlreadySubscribed") => self.sub = Sub::Done,
            Err(_) => {
                self.sub = Sub::Refused;
                log("D-Bus Units: Subscribe refused");
            }
        }
        Ok(())
    }

    /// The count's read failed at `now`: remembered like a read, so a piggyback waits its interval
    /// before asking a systemd that does not answer again.
    pub fn attempted(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// systemd1 changed owner (a `daemon-reexec`, a restart): the new one has no subscriber.
    pub fn new_owner(&mut self) {
        self.sub = Sub::Unsent;
    }

    /// Whether another domain's wake-up reads the count now.
    pub fn due(&self, now: Instant) -> bool {
        should_piggyback(self.last, now, self.opts.piggyback)
    }

    /// Whether `Subscribe` was accepted for the current owner.
    pub fn subscribed(&self) -> bool {
        self.sub == Sub::Done
    }
}
