//! The match rules the reading connection subscribes to, per domain and for the open panel.

use crate::wire::domain::Domain;

/// The signals the bar listens to, by domain: a connection subscribes to
/// its domains' rules only. The bus sends us nothing else (but the
/// NameAcquired every client receives). BlueZ's PropertiesChanged is split
/// by interface (arg0): a headset's volume (MediaTransport1) or track
/// (MediaPlayer1) never reaches the daemon.
pub const MATCH_RULES: [(Domain, &str); 15] = [
    (
        Domain::Network,
        "type='signal',sender='org.freedesktop.NetworkManager',path='/org/freedesktop/NetworkManager',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
    ),
    (
        Domain::Network,
        "type='signal',sender='org.freedesktop.NetworkManager',path_namespace='/org/freedesktop/NetworkManager/ActiveConnection',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
    ),
    (
        Domain::Battery,
        // Narrowed to the device objects: UPower's own root
        // object never sends PropertiesChanged the bar would read. This
        // still matches BAT0 and the line power supplies — a path_namespace
        // can't exclude a few device names — so `Signal::domain` drops
        // those itself (`upower_device_ignored`).
        "type='signal',sender='org.freedesktop.UPower',path_namespace='/org/freedesktop/UPower/devices',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
    ),
    (Domain::Battery, "type='signal',sender='org.freedesktop.UPower',interface='org.freedesktop.UPower'"),
    (
        Domain::Bluetooth,
        "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.bluez.Adapter1'",
    ),
    (
        Domain::Bluetooth,
        "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.bluez.Device1'",
    ),
    (
        Domain::Bluetooth,
        "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.bluez.Battery1'",
    ),
    (Domain::Bluetooth, "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.ObjectManager'"),
    (
        Domain::Power,
        "type='signal',sender='net.hadess.PowerProfiles',path='/net/hadess/PowerProfiles',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='net.hadess.PowerProfiles'",
    ),
    (
        Domain::Network,
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.NetworkManager'",
    ),
    (
        Domain::Battery,
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.UPower'",
    ),
    (
        Domain::Bluetooth,
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'",
    ),
    (
        Domain::Power,
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='net.hadess.PowerProfiles'",
    ),
    // The only Manager property that emits a change is `NFailedUnits`, so this rule
    // alone names no unit, and a `daemon-reexec` brings the owner's change.
    (
        Domain::Units,
        "type='signal',sender='org.freedesktop.systemd1',path='/org/freedesktop/systemd1',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.freedesktop.systemd1.Manager'",
    ),
    (
        Domain::Units,
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.systemd1'",
    ),
];

/// Resuming from sleep (not suspending): every shown domain may have
/// changed while the machine slept. Added once, regardless of which
/// domains are shown — `Signal::is_wake` marks it, `session` re-reads all
/// of `domains`. Reading only: never a call to logind (Suspend, Hibernate,
/// PowerOff… the guardrail already forbids those words in this directory).
pub const LOGIN1_RULE: &str = "type='signal',sender='org.freedesktop.login1',path='/org/freedesktop/login1',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'";

/// The Wi-Fi detail's signals, added when it opens and removed when it
/// closes, never among a session's own rules: an access point's properties, the device's list of
/// access points, the saved connections.
pub const WIFI_RULES: [&str; 5] = [
    "type='signal',sender='org.freedesktop.NetworkManager',path_namespace='/org/freedesktop/NetworkManager/AccessPoint',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
    "type='signal',sender='org.freedesktop.NetworkManager',interface='org.freedesktop.NetworkManager.Device.Wireless',member='AccessPointAdded'",
    "type='signal',sender='org.freedesktop.NetworkManager',interface='org.freedesktop.NetworkManager.Device.Wireless',member='AccessPointRemoved'",
    "type='signal',sender='org.freedesktop.NetworkManager',path='/org/freedesktop/NetworkManager/Settings',interface='org.freedesktop.NetworkManager.Settings',member='NewConnection'",
    "type='signal',sender='org.freedesktop.NetworkManager',path='/org/freedesktop/NetworkManager/Settings',interface='org.freedesktop.NetworkManager.Settings',member='ConnectionRemoved'",
];
