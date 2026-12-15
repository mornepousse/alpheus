//! The Wi-Fi uplink, read on the D-Bus thread only while `[auto] shield` is set: which kind of link
//! carries the machine, the number of its active connection, and whether the Wi-Fi's SSID is one
//! the user trusts. The comparison is made here and the SSID is dropped: it is never stored, sent or
//! logged.
//!
//! Never:
//! - keep or send an SSID: only the verdict of the comparison leaves `read`;
//! - log: nothing here names a network, so nothing here writes a line;
//! - act: the Shield switch is the daemon's, through the executor.
//!
//! See: docs/features/auto.md ("Shield"), docs/decisions.md.

use super::{Bus, NM, network, optional, wifi};
use std::io;

/// What carries the machine, as automatic Shield judges it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uplink {
    /// No activated Wi-Fi or Ethernet connection (a VPN alone included), or no NetworkManager.
    Offline,
    /// A cable. `id`: the number ending the active connection's path.
    Ethernet { id: u32 },
    /// A Wi-Fi, which decides when a cable is up too. `trusted`: its SSID is in the user's list.
    Wifi { id: u32, trusted: bool },
}

/// `[auto] shield`'s trusted SSIDs. Its `Debug` shows nothing of them: the list rides in the session's
/// state, which is formatted, and a name never reaches a log or a dump.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Trusted(std::sync::Arc<[String]>);

impl Trusted {
    pub fn new(names: &[String]) -> Trusted {
        Trusted(names.into())
    }

    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

impl std::fmt::Debug for Trusted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Trusted({} names)", self.0.len())
    }
}

/// NMActiveConnectionState: activated.
const ACTIVATED: i64 = 2;

/// The number ending an active connection's path: NetworkManager makes a new one at each activation.
fn id_of(path: &str) -> Option<u32> {
    path.rsplit('/').next()?.parse().ok()
}

/// The uplink, the first activated Wi-Fi winning over any cable. None: no verdict, because the Wi-Fi's
/// access point cannot be read (it went away between two calls, no SSID): the next network signal
/// judges again, and nothing is decided on a guess. NetworkManager absent: Offline.
pub fn read(bus: &mut dyn Bus, trusted: &[String]) -> io::Result<Option<Uplink>> {
    let Some(nm) = bus.owner(NM)? else { return Ok(Some(Uplink::Offline)) };
    let root = bus.get_all(&nm, network::PATH, network::INTERFACE)?;
    let mut cable = None;
    for path in root.paths("ActiveConnections") {
        let Some(active) = optional(bus.get_all(&nm, path, network::ACTIVE))? else { continue };
        if active.int("State") != Some(ACTIVATED) {
            continue;
        }
        let Some(id) = id_of(path) else { continue };
        match active.str("Type") {
            Some("802-11-wireless") => {
                let access_point = active.path("SpecificObject").map(String::from);
                let ap = match access_point {
                    Some(ap) => optional(bus.get_all(&nm, &ap, wifi::ACCESS_POINT))?,
                    None => None,
                };
                let Some(ssid) = ap.as_ref().and_then(|p| p.bytes("Ssid")) else { return Ok(None) };
                let trusted = trusted.iter().any(|t| t.as_bytes() == ssid);
                return Ok(Some(Uplink::Wifi { id, trusted }));
            }
            Some("802-3-ethernet") if cable.is_none() => cable = Some(id),
            _ => {}
        }
    }
    Ok(Some(cable.map_or(Uplink::Offline, |id| Uplink::Ethernet { id })))
}

#[cfg(test)]
mod tests;
