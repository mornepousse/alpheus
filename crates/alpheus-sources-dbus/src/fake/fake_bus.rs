//! A system bus in memory for the tests, never a real bus.
//!
//! It is filled with the replies recorded on
//! the workstation (tests/fixtures/dbus-*.json, anonymized). Records every call, and refuses —
//! panics on — a call addressed to a
//! well-known name: on a real bus, that call could start the service.
//!
//! Never:
//! - reach a real bus: every test of a D-Bus domain runs against this, and a call addressed to a
//!   well-known name panics here, because on a real bus that call could start the service
//!   (AGENTS.md: never a real system or session bus in a test);
//! - hold anything that is not anonymised: the recorded replies are fixtures with no SSID, address,
//!   serial or profile name in them.
//!
//! See: CONTRIBUTING.md (fakes and private buses), AGENTS.md ("Rules for agents"),
//! docs/ARCHITECTURE.md ("Tests").

use crate::fake::step::Step;
use crate::fake::workstation::BLUEZ_OWNER;
use crate::fake::workstation::NM_OWNER;
use crate::fake::workstation::UPOWER_OWNER;

use crate::bluetooth::bt_tap::BtTap;
use crate::machine::units;
use crate::nm::vpn::vpn_tap::VpnTap;
use crate::nm::wifi;
use crate::nm::wifi::wifi_tap::WifiTap;
use crate::session::taps::charge_tap::ChargeTap;
use crate::session::taps::units_tap::UnitsTap;
use crate::wire::bus::Bus;
use crate::wire::names::BLUEZ;
use crate::wire::names::NM;
use crate::wire::names::UPOWER;
use crate::wire::objects::Objects;
use crate::wire::outage::service_gone;
use crate::wire::props::Props;
use crate::wire::props::busctl;
use crate::wire::signal::Signal;
use crate::wire::signal::under;
use alpheus_sources::network::saved::Saved;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

const NM_ROOT: &str = include_str!("../../tests/fixtures/dbus-nm-root.json");
const NM_ACTIVE: [(u32, &str); 4] = [
    (10, include_str!("../../tests/fixtures/dbus-nm-active-10.json")),
    (9, include_str!("../../tests/fixtures/dbus-nm-active-9.json")),
    (3, include_str!("../../tests/fixtures/dbus-nm-active-3.json")),
    (2, include_str!("../../tests/fixtures/dbus-nm-active-2.json")),
];
const UPOWER_DEVICES: [(&str, &str); 4] = [
    ("DisplayDevice", include_str!("../../tests/fixtures/dbus-upower-display.json")),
    ("battery_BAT0", include_str!("../../tests/fixtures/dbus-upower-bat0.json")),
    ("battery_hidpp_battery_1", include_str!("../../tests/fixtures/dbus-upower-mouse.json")),
    ("line_power_AC", include_str!("../../tests/fixtures/dbus-upower-ac.json")),
];
const UPOWER_LIST: &str = include_str!("../../tests/fixtures/dbus-upower-devices.json");
const BLUEZ_OBJECTS: &str = include_str!("../../tests/fixtures/dbus-bluez-objects.json");

pub struct FakeBus {
    /// Running services: well-known name → unique name.
    pub owners: BTreeMap<&'static str, &'static str>,
    /// (path, interface) → properties.
    pub props: BTreeMap<(String, String), Props>,
    /// Paths whose GetAll fails with a real error (an outage, not an absence).
    pub failing: BTreeSet<String>,
    /// Paths whose GetAll fails as the bus itself going away mid-call would
    /// (`io::ErrorKind::UnexpectedEof`, as `dbusrs_bus::error` maps
    /// `Disconnected`): distinct from `failing` (a service that just times
    /// out), to prove a domain's own read failing this way is tagged
    /// `Outage::Bus`, not `Outage::Domain`.
    pub disconnecting: BTreeSet<String>,
    /// Paths whose interface is gone while the object stays: `InvalidArgs`, as BlueZ answers.
    pub no_interface: BTreeSet<String>,
    pub bluez: Objects,
    pub devices: Vec<String>,
    /// NetworkManager's GetDevices answer; None: not there (the recording has none): NotFound.
    pub nm_devices: Option<Vec<String>>,
    /// ListConnections' answer; None: NotFound.
    pub connections: Option<Vec<String>>,
    /// GetSettings' answers by path, already reduced (None: not a Wi-Fi profile).
    pub settings: BTreeMap<String, Option<Saved>>,
    /// Paths whose ListConnections or GetSettings finds NetworkManager gone mid-call (ServiceUnknown).
    pub gone: BTreeSet<String>,
    /// Paths whose GetSettings NetworkManager refuses (Settings.PermissionDenied: another user's).
    pub denied: BTreeSet<String>,
    /// (AddMatch?, rule) refused, as a bus at its limits or timing out would (the call recorded).
    pub failing_rules: BTreeSet<(bool, String)>,
    /// AddMatch rules the bus applies, its reply then lost (a timeout after the bus took it).
    pub late_rules: BTreeSet<String>,
    /// The match rules the bus holds for this connection (added, not refused, not removed yet).
    pub rules: Vec<String>,
    /// The quick panel's tap, which a script's step sets (no socket pair: nothing to wake).
    pub tap: Arc<WifiTap>,
    /// The Bluetooth panel's, the same way.
    pub bt_tap: Arc<BtTap>,
    /// The VPN reading's, the same way.
    pub vpn_tap: Arc<VpnTap>,
    /// The failed-units count's, the same way.
    pub units_tap: Arc<UnitsTap>,
    /// The charge limit's, the same way (a step asks through it).
    pub charge_tap: Arc<ChargeTap>,
    /// systemd's `NFailedUnits`, answered while it runs (`with_systemd`).
    pub n_failed: u32,
    /// `Subscribe` is refused (an error reply), as a manager that does not take it would.
    pub refuse_subscribe: bool,
    /// `Subscribe` fails with this error text (name, then message).
    pub subscribe_error: Option<&'static str>,
    /// The fake clock the piggyback reads: a script's step moves it (`advance`).
    pub clock: Instant,
    pub script: VecDeque<Step>,
    /// UPower can be D-Bus-activated: `start_upower` then gives it its owner.
    pub upower_activatable: bool,
    /// `start_upower` calls so far (readable from a publish closure).
    pub starts: Arc<std::sync::atomic::AtomicU32>,
    pub calls: Vec<String>,
}

impl FakeBus {
    /// A bus where nothing runs.
    pub fn empty() -> FakeBus {
        FakeBus {
            owners: BTreeMap::new(),
            props: BTreeMap::new(),
            failing: BTreeSet::new(),
            disconnecting: BTreeSet::new(),
            no_interface: BTreeSet::new(),
            bluez: Objects::new(),
            devices: Vec::new(),
            nm_devices: None,
            connections: None,
            settings: BTreeMap::new(),
            gone: BTreeSet::new(),
            denied: BTreeSet::new(),
            failing_rules: BTreeSet::new(),
            late_rules: BTreeSet::new(),
            rules: Vec::new(),
            tap: Arc::default(),
            bt_tap: Arc::default(),
            vpn_tap: Arc::default(),
            units_tap: Arc::default(),
            charge_tap: Arc::default(),
            n_failed: 0,
            refuse_subscribe: false,
            subscribe_error: None,
            clock: Instant::now(),
            script: VecDeque::new(),
            upower_activatable: false,
            starts: Arc::default(),
            calls: Vec::new(),
        }
    }

    /// The workstation as recorded on 2026-10-04: Ethernet primary, the
    /// Wi-Fi up too, two WireGuard tunnels; battery charging at 92 %, a
    /// mouse at 100 %; Bluetooth on, the headset paired but not connected.
    pub fn workstation() -> FakeBus {
        let mut b = FakeBus::empty();
        b.owners = [(NM, NM_OWNER), (UPOWER, UPOWER_OWNER), (BLUEZ, BLUEZ_OWNER)].into();
        b.set("/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", NM_ROOT);
        for (n, json) in NM_ACTIVE {
            b.set(
                &format!("/org/freedesktop/NetworkManager/ActiveConnection/{n}"),
                "org.freedesktop.NetworkManager.Connection.Active",
                json,
            );
        }
        for (device, json) in UPOWER_DEVICES {
            b.set(&format!("/org/freedesktop/UPower/devices/{device}"), "org.freedesktop.UPower.Device", json);
        }
        b.devices = busctl::paths(UPOWER_LIST);
        b.bluez = busctl::objects(BLUEZ_OBJECTS);
        b
    }

    /// Moves the fake clock forward.
    pub fn advance(&mut self, by: Duration) {
        self.clock += by;
    }

    /// How many `Get`s of the count were made.
    pub fn units_gets(&self) -> usize {
        self.calls.iter().filter(|c| c.starts_with("Get ")).count()
    }

    /// How many `Subscribe`s were sent.
    pub fn subscribes(&self) -> usize {
        self.calls.iter().filter(|c| c.starts_with("Subscribe ")).count()
    }

    /// A call's destination must be a unique name (see the module comment).
    /// A unique name nobody holds any more: NotFound, like a real bus.
    fn reach(&self, destination: &str) -> io::Result<()> {
        assert!(destination.starts_with(':'), "call to the well-known name {destination}: D-Bus activation could start it");
        if self.owners.values().any(|o| *o == destination) { Ok(()) } else { Err(service_gone(format!("ServiceUnknown: {destination}"))) }
    }
}

impl Bus for FakeBus {
    fn owner(&mut self, service: &str) -> io::Result<Option<String>> {
        self.calls.push(format!("GetNameOwner {service}"));
        Ok(self.owners.get(service).map(|o| o.to_string()))
    }

    fn start_upower(&mut self) -> io::Result<()> {
        self.calls.push(format!("StartServiceByName {UPOWER}"));
        self.starts.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if !self.upower_activatable {
            return Err(service_gone(format!("org.freedesktop.DBus.Error.ServiceUnknown: {UPOWER}")));
        }
        self.owners.insert(UPOWER, UPOWER_OWNER);
        Ok(())
    }

    fn get_all(&mut self, destination: &str, path: &str, interface: &str) -> io::Result<Props> {
        self.calls.push(format!("GetAll {destination} {path} {interface}"));
        self.reach(destination)?;
        if self.disconnecting.contains(path) {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("Disconnected: {path}")));
        }
        if self.failing.contains(path) {
            return Err(io::Error::other(format!("timeout: {path}")));
        }
        if self.no_interface.contains(path) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("InvalidArgs: {path}")));
        }
        self.props
            .get(&(path.to_string(), interface.to_string()))
            .cloned()
            .or_else(|| {
                // BlueZ's objects live in `bluez` (the recording's ObjectManager answer).
                if !under(path, "/org/bluez") {
                    return None;
                }
                self.bluez.get(path).and_then(|i| i.get(interface)).cloned()
            })
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("UnknownObject: {path}")))
    }

    fn managed_objects(&mut self, destination: &str) -> io::Result<Objects> {
        self.calls.push(format!("GetManagedObjects {destination}"));
        self.reach(destination)?;
        // "/": the only path `managed_objects` ever reads (GetManagedObjects
        // is always called at the root) — a wedged BlueZ, every read timing
        // out.
        if self.failing.contains("/") {
            return Err(io::Error::other("timeout: /"));
        }
        Ok(self.bluez.clone())
    }

    fn enumerate_devices(&mut self, destination: &str) -> io::Result<Vec<String>> {
        self.calls.push(format!("EnumerateDevices {destination}"));
        self.reach(destination)?;
        Ok(self.devices.clone())
    }

    fn get_u32(&mut self, destination: &str, path: &str, interface: &str, property: &str) -> io::Result<u32> {
        self.calls.push(format!("Get {destination} {path} {interface} {property}"));
        self.reach(destination)?;
        assert_eq!((path, interface, property), (units::PATH, units::MANAGER, units::PROPERTY), "a Get that is not systemd's count");
        if self.disconnecting.contains(path) {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("Disconnected: {path}")));
        }
        if self.failing.contains(path) {
            return Err(io::Error::other(format!("timeout: {path}")));
        }
        Ok(self.n_failed)
    }

    fn subscribe_units(&mut self, destination: &str) -> io::Result<()> {
        self.calls.push(format!("Subscribe {destination}"));
        self.reach(destination)?;
        if let Some(e) = self.subscribe_error {
            return Err(io::Error::other(e));
        }
        if self.refuse_subscribe {
            return Err(io::Error::other("AccessDenied: Subscribe"));
        }
        Ok(())
    }

    fn now(&self) -> Instant {
        self.clock
    }

    fn get_devices(&mut self, destination: &str) -> io::Result<Vec<String>> {
        self.calls.push(format!("GetDevices {destination}"));
        self.reach(destination)?;
        self.nm_devices.clone().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "UnknownMethod: GetDevices"))
    }

    fn list_connections(&mut self, destination: &str) -> io::Result<Vec<String>> {
        self.calls.push(format!("ListConnections {destination}"));
        self.reach(destination)?;
        if self.gone.contains(wifi::SETTINGS_PATH) {
            return Err(service_gone(format!("ServiceUnknown: {destination}")));
        }
        if self.failing.contains(wifi::SETTINGS_PATH) {
            return Err(io::Error::other(format!("timeout: {}", wifi::SETTINGS_PATH)));
        }
        self.connections.clone().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "UnknownMethod: ListConnections"))
    }

    fn get_settings(&mut self, destination: &str, path: &str) -> io::Result<Option<Saved>> {
        self.calls.push(format!("GetSettings {destination} {path}"));
        self.reach(destination)?;
        if self.gone.contains(path) {
            return Err(service_gone(format!("ServiceUnknown: {destination}")));
        }
        if self.denied.contains(path) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("PermissionDenied: {path}")));
        }
        if self.failing.contains(path) {
            return Err(io::Error::other(format!("timeout: {path}")));
        }
        self.settings.get(path).cloned().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("UnknownObject: {path}")))
    }

    fn match_rule(&mut self, rule: &str, add: bool) -> io::Result<()> {
        self.calls.push(format!("{} {rule}", if add { "AddMatch" } else { "RemoveMatch" }));
        if self.failing_rules.contains(&(add, rule.to_string())) {
            return Err(io::Error::other(format!("timeout: {rule}")));
        }
        if add {
            self.rules.push(rule.to_string());
            if self.late_rules.contains(rule) {
                return Err(io::Error::new(io::ErrorKind::TimedOut, format!("NoReply: {rule}")));
            }
        } else {
            // As the bus driver answers a rule it does not hold.
            let i =
                self.rules.iter().position(|r| r == rule).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "MatchRuleNotFound"))?;
            self.rules.remove(i);
        }
        Ok(())
    }

    fn next_signal(&mut self) -> io::Result<Signal> {
        let Some((s, change)) = self.script.pop_front() else {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "end of the scripted session"));
        };
        change(self);
        Ok(s)
    }
}
