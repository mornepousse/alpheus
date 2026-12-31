//! `Line`, one line of the panel as drawn, and the lines drawn now (`lines`).
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use crate::layout::row::{Row, shown};
use crate::panel::live::Live;
use crate::panel::quick::Quick;

/// One line of the panel as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Row(Row),
    /// A blank row the painter draws as a 1 px line.
    Separator,
    /// The outputs detail's "‹ Outputs".
    Header,
    /// The n-th of `Quick::sinks`.
    Sink(usize),
    /// The Wi-Fi detail's "‹ Wi-Fi".
    WifiHeader,
    /// The n-th of the Wi-Fi detail's networks (`Wifi::networks`).
    Network(usize),
    /// "Wi-Fi is off", "Searching…", "No networks".
    WifiNote(&'static str),
    /// "Log in…": the Wi-Fi detail's captive portal row.
    PortalLogin,
    /// "More…" (`[quick] wifi_more`).
    WifiMore,
    /// The Wi-Fi detail's password field, under its network.
    Password,
    /// The Bluetooth detail's "‹ Bluetooth" (selectable: Space powers the adapter).
    BtHeader,
    /// The n-th of the Bluetooth detail's devices (`Bt::devices`).
    BtDevice(usize),
    /// The "Nearby" heading over the devices found while the detail is open.
    BtNearby,
    /// "Bluetooth is off".
    BtNote(&'static str),
    /// The pairing code under its device.
    BtCode,
    /// The VPN detail's "‹ VPN".
    VpnHeader,
    /// The n-th of the VPN detail's profiles (`Vpn::listed`).
    VpnProfile(usize),
    /// "More…" (`[quick] vpn_more`).
    VpnMore,
    /// The Shield detail's "‹ Shield".
    ShieldHeader,
    /// The n-th of the Shield detail's blocked devices.
    ShieldDevice(usize),
    /// "Reading…", "No blocked device", "Cannot list the devices", "Shield is off".
    ShieldNote(&'static str),
    /// The do-not-disturb detail's "‹ Do not disturb".
    DndHeader,
    /// The n-th of the do-not-disturb detail's choices (`dnd::CHOICES`).
    DndChoice(usize),
    /// The battery detail's "‹ Battery".
    BatteryHeader,
    /// Its live wattage and estimated remaining time.
    BatteryPower,
    /// Its health line.
    BatteryHealth,
    /// Its limit thresholds line.
    BatteryLimit,
    /// Its one button, the only selectable line.
    BatteryButton,
}

/// The lines drawn: the rows with a separator between two blocks; in the detail, its header, a
/// separator and the sinks.
pub fn lines(live: &Live, q: &Quick) -> Vec<Line> {
    if q.bt.open {
        return q.bt.lines();
    }
    if q.vpn.open {
        return q.vpn.lines(live.config);
    }
    if q.dnd.open {
        return q.dnd.lines();
    }
    if q.battery.open {
        return q.battery.lines(live);
    }
    if q.shield.open {
        return q.shield.lines();
    }
    if q.wifi.open {
        return q.wifi.lines(live.config);
    }
    if q.detail {
        let mut v = vec![Line::Header, Line::Separator];
        v.extend((0..q.sinks.len()).map(Line::Sink));
        return v;
    }
    let mut v = Vec::new();
    let mut block = None;
    for r in shown(live, q) {
        if block.is_some_and(|b| b != r.group()) {
            v.push(Line::Separator);
        }
        block = Some(r.group());
        v.push(Line::Row(r));
    }
    v
}
