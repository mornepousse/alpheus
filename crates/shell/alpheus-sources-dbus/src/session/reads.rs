//! What a session reads into its state: one domain, every wanted domain, the panels' readings.

use crate::battery::upower;
use crate::bluetooth::bluez;
use crate::machine::power;
use crate::machine::units;
use crate::nm::network;
use crate::nm::uplink;
use crate::session::system_state::SystemState;
use crate::session::units::is_units_error;
use crate::wire::bus::Bus;
use crate::wire::domain::Domain;
use crate::wire::domain_log::DomainLog;
use crate::wire::outage::Outage;
use crate::wire::outage::outage_of;
use crate::wire::outage::tag;
use crate::wire::outage::worth_logging;
use alpheus_base::log::write as log;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use std::io;

/// The uplink into `s` with the network read, only with a trusted list: the same service, so its
/// failure is the network domain's.
fn uplinked(bus: &mut dyn Bus, s: &mut SystemState) -> io::Result<()> {
    let Some(trusted) = s.trusted.clone() else { return Ok(()) };
    s.uplink = uplink::read(bus, trusted.as_slice())?;
    Ok(())
}

/// Re-reads `d` into `s`. Err: the read failed for real (a timeout…), the
/// domain is now None, tagged `Outage::Domain(d)` so a caller
/// can blank just that domain rather than the whole state — unless the
/// failure is the bus itself going away mid-call (`UnexpectedEof`), tagged
/// `Outage::Bus` instead: nothing can be
/// trusted then, not just `d`. An absence (NotFound) also gives None, but is
/// not an error.
pub(super) fn read(bus: &mut dyn Bus, d: Domain, s: &mut SystemState, log_state: &mut DomainLog) -> io::Result<()> {
    let r = match d {
        Domain::Network => network::read(bus).and_then(|v| {
            s.network = Some(v);
            uplinked(bus, s)
        }),
        Domain::Bluetooth => bluez::read(bus).map(|v| s.bluetooth = Some(v)),
        Domain::Battery => upower::read_limitable(bus).map(|(v, l)| {
            s.battery = Some(v);
            s.charge = l;
        }),
        Domain::Power => power::read(bus).map(|v| s.power = Some(v)),
        Domain::Units => units::read(bus).map(|v| s.units = v),
    };
    let Err(e) = r else {
        log_state.note_success(d);
        return Ok(());
    };
    match d {
        Domain::Network => {
            s.network = None;
            s.uplink = None;
        }
        Domain::Bluetooth => s.bluetooth = None,
        Domain::Battery => {
            s.battery = None;
            s.charge = None;
        }
        Domain::Power => s.power = None,
        Domain::Units => s.units = None,
    }
    // Rate limited per domain: NotFound never logs
    // (worth_logging), and a short-circuiting `&&` means it never touches
    // `log_state` either — an absence doesn't arm or disarm the limiter.
    if worth_logging(e.kind()) && log_state.note_failure(d) {
        log(&format!("D-Bus {d:?}: {word}", word = alpheus_base::log::error_word(&e)));
    }
    if e.kind() == io::ErrorKind::NotFound {
        return Ok(());
    }
    // A bus disconnect mid-call is the
    // whole connection going away, not this domain alone: tagging it
    // `Outage::Domain(d)` would leave the other domains showing their last
    // value for a whole backoff round after nothing can be trusted any more.
    let outage = if e.kind() == io::ErrorKind::UnexpectedEof { Outage::Bus } else { Outage::Domain(d) };
    Err(tag(e, outage))
}

/// Reads every domain in `domains` into `s`; the first real failure (not an
/// absence), if any — unless a later failure is the bus itself going away
/// (`Outage::Bus`): that one always wins over an
/// earlier `Outage::Domain`, stale the moment the connection itself is
/// gone. Used both for the initial state and for logind's
/// `PrepareForSleep(false)`, which re-reads all of them at once.
/// `units_ok` is set to whether the count's own read succeeded (an absence is a success): the
/// aggregate error may belong to another domain.
pub(super) fn read_all(
    bus: &mut dyn Bus,
    domains: &[Domain],
    s: &mut SystemState,
    log_state: &mut DomainLog,
    units_ok: &mut bool,
) -> Option<io::Error> {
    let mut failed: Option<io::Error> = None;
    *units_ok = false;
    for d in domains {
        let r = read(bus, *d, s, log_state);
        if *d == Domain::Units {
            *units_ok = r.is_ok();
            // A failed count is not a failed session: the count is unknown
            // for this read, logged under the rate limit, and the other domains carry on.
            if r.as_ref().is_err_and(is_units_error) {
                continue;
            }
        }
        if let Err(e) = r {
            let already_bus = failed.as_ref().is_some_and(|f| outage_of(f) == Outage::Bus);
            if failed.is_none() || (!already_bus && outage_of(&e) == Outage::Bus) {
                failed = Some(e);
            }
        }
    }
    failed
}

/// A panel reading's result into `slot`. Err when the bus itself went away, tagged so (every domain
/// blanked, never `domain` alone), or on any other error: `domain`'s outage, so the session ends and
/// the reconnection drops every rule, the other modules kept meanwhile. The reading is dropped
/// either way.
fn panel_into<T>(r: io::Result<Option<T>>, slot: &mut Option<T>, domain: Domain) -> io::Result<()> {
    r.map(|v| *slot = v).map_err(|e| {
        *slot = None;
        let outage = if e.kind() == io::ErrorKind::UnexpectedEof { Outage::Bus } else { Outage::Domain(domain) };
        tag(e, outage)
    })
}

/// A Wi-Fi read's result into `s`: the network domain's outage (a detail rule that could not be
/// removed).
pub(super) fn wifi_into(r: io::Result<Option<WifiState>>, s: &mut SystemState) -> io::Result<()> {
    panel_into(r, &mut s.wifi, Domain::Network)
}

/// A Bluetooth read's result into `s`: the Bluetooth domain's outage.
pub(super) fn bt_into(r: io::Result<Option<BtView>>, s: &mut SystemState) -> io::Result<()> {
    panel_into(r, &mut s.bt, Domain::Bluetooth)
}

/// A VPN read's result into `s`: the network domain's outage (NetworkManager is where it is read).
pub(super) fn vpn_into(r: io::Result<Option<VpnState>>, s: &mut SystemState) -> io::Result<()> {
    panel_into(r, &mut s.vpn, Domain::Network)
}
