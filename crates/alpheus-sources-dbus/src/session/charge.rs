//! The charge limit's turn inside a session.

use crate::battery::charge::charging::Charging;
use crate::session::reads::read;
use crate::session::system_state::SystemState;
use crate::wire::bus::Bus;
use crate::wire::domain::Domain;
use crate::wire::domain_log::DomainLog;
use std::io;

/// The charge limit's turn, when there is a keeper: the answer taken, the battery read again when
/// there was one (its failure is the caller's, to publish first), then the keeper's turn, whose
/// flag is stamped whatever the re-read said.
pub(super) fn charged(
    charge: &mut Option<&mut Charging<'_>>,
    bus: &mut dyn Bus,
    s: &mut SystemState,
    log_state: &mut DomainLog,
) -> io::Result<()> {
    let Some(c) = charge else { return Ok(()) };
    let reread = if c.take_answer() { read(bus, Domain::Battery, s, log_state) } else { Ok(()) };
    let on_mains = s.battery.as_ref().and_then(|b| b.on_mains);
    s.charge_one_shot = c.turn(s.charge.as_ref(), on_mains);
    reread
}
