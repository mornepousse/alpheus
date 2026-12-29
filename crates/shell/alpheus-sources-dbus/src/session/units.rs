//! The failed-units count in a session: its read made non-fatal, and the loop told it was read.

use crate::machine::units_link::UnitsLink;
use crate::wire::bus::Bus;
use crate::wire::domain::Domain;
use crate::wire::outage::Outage;
use crate::wire::outage::outage_of;
use std::io;
use std::time::Instant;

/// Whether `e` is the failed-units count's own read error (not the bus going away, which is
/// tagged `Outage::Bus` and stays fatal).
pub(super) fn is_units_error(e: &io::Error) -> bool {
    outage_of(e) == Outage::Domain(Domain::Units)
}

/// The count's read, made non-fatal: `Ok(true)` it was read, `Ok(false)` it failed for real (the
/// count is None, already logged; the attempt is remembered so a piggyback does not retry a
/// systemd that times out at every wake-up), any other error is returned as it is.
pub(super) fn units_soft(r: io::Result<()>, link: &mut UnitsLink, now: Instant) -> io::Result<bool> {
    match r {
        Ok(()) => Ok(true),
        Err(e) if is_units_error(&e) => {
            link.attempted(now);
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// What the session does after a read of the failed-units count (`domains` holds `Units` and the
/// read did not fail): the read is remembered for the piggyback, systemd is subscribed to when
/// wanted, and the loop is told the count was just read (`units_read`, outside the compared
/// state: two reads of the same count are two words, one publication). False: the loop is gone.
pub(super) fn units_done(
    link: &mut UnitsLink,
    bus: &mut dyn Bus,
    count: Option<u32>,
    units_read: &mut dyn FnMut() -> bool,
) -> io::Result<bool> {
    let now = bus.now();
    link.read_done(bus, count, now)?;
    Ok(units_read())
}
