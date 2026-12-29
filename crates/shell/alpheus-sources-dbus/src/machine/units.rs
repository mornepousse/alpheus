//! systemd's failed-units count, `NFailedUnits` of the Manager object, and nothing else.
//!
//! It is read through the owner's unique name like every other domain. Never `GetAll` (the
//! Manager's own carries its `Environment`, which may hold secrets), never a unit name: the daemon
//! counts, it does not list.
//!
//! Systemd sends the Manager's `PropertiesChanged` only while some client has called `Subscribe`,
//! so the session subscribes once after its first successful read (`UnitsLink`), only when
//! `[failed] subscribe` is on (it is on by default). The triggers that hold whatever the subscription
//! (resume, a poke) re-read it all the same; the piggyback on another domain's wake-up is skipped
//! while subscribed.
//!
//! Never:
//! - ask for the whole interface: one `Get` of one property, never a `GetAll`
//!   (`the_user_manager_is_asked_for_one_property_and_subscribed_to`, and docs/decisions.md, "The
//!   failed-units count is asked for one property, never the whole interface");
//! - call a method that starts, stops or resets anything of systemd's
//!   (`no_acting_systemd1_method_in_the_daemon`); `Subscribe` is the one call that asks systemd to
//!   do something, and it changes nothing on the machine;
//! - read a unit's name: the daemon counts, and the control center's Diag tab is where the names
//!   are.
//!
//! See: docs/features/failed.md, docs/features/control-center.md (the Diag tab),
//! docs/decisions.md ("The failed-units count is pushed by a subscription, and read on triggers
//! when it is off").

use crate::wire::bus::Bus;

use crate::wire::names::SYSTEMD1;
use std::io;
use std::time::{Duration, Instant};

pub const PATH: &str = "/org/freedesktop/systemd1";
pub const MANAGER: &str = "org.freedesktop.systemd1.Manager";
/// The one property read.
pub const PROPERTY: &str = "NFailedUnits";
/// How long after the last read another domain's wake-up reads the count once more.
pub const PIGGYBACK: Duration = Duration::from_secs(60);

/// The system manager's count of failed units; None: nobody owns `org.freedesktop.systemd1`.
/// `Get` of that one property, never `GetAll`.
pub fn read(bus: &mut dyn Bus) -> io::Result<Option<u32>> {
    let Some(owner) = bus.owner(SYSTEMD1)? else { return Ok(None) };
    bus.get_u32(&owner, PATH, MANAGER, PROPERTY).map(Some)
}

/// Whether a wake-up for another domain reads the count once more: it was never read, or last
/// read `interval` ago or more.
pub fn should_piggyback(last: Option<Instant>, now: Instant, interval: Duration) -> bool {
    last.is_none_or(|t| now.saturating_duration_since(t) >= interval)
}
