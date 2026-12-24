//! The variations a test makes on the recorded workstation: a service started, a device added.

use crate::fake::fake_bus::FakeBus;
use crate::fake::workstation::AP;
use crate::fake::workstation::POWER_OWNER;
use crate::fake::workstation::SYSTEMD_OWNER;
use crate::fake::workstation::WIFI_DEVICE;
use crate::fake::workstation::WIRED_DEVICE;

use crate::machine::power;
use crate::nm::wifi;
use crate::wire::names::POWER_PROFILES;
use crate::wire::names::SYSTEMD1;
use crate::wire::prop::Prop;
use crate::wire::props::Props;
use crate::wire::props::busctl;
use alpheus_sources::network::saved::Saved;
use alpheus_sources::network::wifi::saved_wifi::SavedWifi;
use std::collections::BTreeMap;
use std::time::Duration;

/// Fictional: power-profiles-daemon's shape, made-up drivers and version.
const POWER_PROFILES_JSON: &str = include_str!("../../tests/fixtures/dbus-powerprofiles.json");

impl FakeBus {
    pub(super) fn set(&mut self, path: &str, interface: &str, json: &str) {
        self.props.insert((path.into(), interface.into()), busctl::get_all(json));
    }

    /// A recorded object's properties, to change one in a test.
    pub fn props_mut(&mut self, path: &str, interface: &str) -> &mut Props {
        self.props.get_mut(&(path.to_string(), interface.to_string())).expect("recorded object")
    }

    /// power-profiles-daemon running, `active` its active profile (the fixture's three offered).
    pub fn with_power_profiles(&mut self, active: &str) {
        self.owners.insert(POWER_PROFILES, POWER_OWNER);
        self.set(power::PATH, power::INTERFACE, POWER_PROFILES_JSON);
        self.props_mut(power::PATH, power::INTERFACE).0.insert("ActiveProfile".into(), Prop::Str(active.into()));
    }

    /// A second battery, a copy of the recorded one, listed by `EnumerateDevices`.
    pub fn with_second_battery(&mut self) {
        let path = "/org/freedesktop/UPower/devices/battery_BAT1";
        let props = self.props_mut("/org/freedesktop/UPower/devices/battery_BAT0", "org.freedesktop.UPower.Device").clone();
        self.props.insert((path.into(), "org.freedesktop.UPower.Device".into()), props);
        self.devices.push(path.into());
        self.devices.sort();
    }

    /// A second line power (a USB-C port), a copy of the recorded one with its own `Online`.
    pub fn with_second_line_power(&mut self, online: bool) {
        let path = "/org/freedesktop/UPower/devices/line_power_ucsi_source_psy_USBC000o001";
        assert!(self.devices.contains(&path.to_string()), "the recorded device list holds this port");
        let mut props = self.props_mut("/org/freedesktop/UPower/devices/line_power_AC", "org.freedesktop.UPower.Device").clone();
        props.0.insert("Online".into(), Prop::Bool(online));
        self.props.insert((path.into(), "org.freedesktop.UPower.Device".into()), props);
    }

    /// systemd running, with `n` failed units.
    pub fn with_systemd(&mut self, n: u32) {
        self.owners.insert(SYSTEMD1, SYSTEMD_OWNER);
        self.n_failed = n;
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

    /// Synthesized around the recording (fictional networks): a wired device, then the Wi-Fi device
    /// of the recorded Wi-Fi connection, activated, on AccessPoint/10 ("MON_WIFI_1" as the recording
    /// names it, 70 %, WPA2), with 11 ("Voisin-Test", 30 %, WPA2), 12 ("Cafe-Libre", 55 %, open) and 13
    /// (hidden) around. Hardware addresses from the documentation range.
    pub fn with_wifi(&mut self) {
        let props = |pairs: Vec<(&str, Prop)>| Props(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        self.nm_devices = Some(vec![WIRED_DEVICE.into(), WIFI_DEVICE.into()]);
        self.props.insert((WIRED_DEVICE.into(), wifi::DEVICE.into()), props(vec![("DeviceType", Prop::Int(1)), ("State", Prop::Int(100))]));
        let active = Prop::Path("/org/freedesktop/NetworkManager/ActiveConnection/9".into());
        self.props.insert(
            (WIFI_DEVICE.into(), wifi::DEVICE.into()),
            props(vec![("DeviceType", Prop::Int(2)), ("State", Prop::Int(100)), ("ActiveConnection", active)]),
        );
        let listed: Vec<String> = (10..=13).map(|n| format!("{AP}/{n}")).collect();
        self.props.insert(
            (WIFI_DEVICE.into(), wifi::WIRELESS.into()),
            props(vec![("ActiveAccessPoint", Prop::Path(format!("{AP}/10"))), ("AccessPoints", Prop::Paths(listed))]),
        );
        for (n, ssid, strength, rsn) in
            [(10, "MON_WIFI_1", 70, 0x188), (11, "Voisin-Test", 30, 0x188), (12, "Cafe-Libre", 55, 0), (13, "", 20, 0x188)]
        {
            self.props.insert(
                (format!("{AP}/{n}"), wifi::ACCESS_POINT.into()),
                props(vec![
                    ("Ssid", Prop::Bytes(ssid.as_bytes().to_vec())),
                    ("Strength", Prop::Int(strength)),
                    ("Flags", Prop::Int(if rsn == 0 { 0 } else { 1 })),
                    ("WpaFlags", Prop::Int(0)),
                    ("RsnFlags", Prop::Int(rsn)),
                    ("HwAddress", Prop::Str(format!("00:00:5E:00:53:{n:02X}"))),
                ]),
            );
        }
        // The recorded Wi-Fi connection's profile (Settings/3, its uuid in dbus-nm-active-9.json),
        // and a wired one.
        let (home, wired) = ("/org/freedesktop/NetworkManager/Settings/3", "/org/freedesktop/NetworkManager/Settings/4");
        self.connections = Some(vec![home.into(), wired.into()]);
        self.settings.insert(
            home.into(),
            Some(Saved::Wifi(SavedWifi { uuid: "00000000-0000-0000-0000-000000000009".into(), ssid: b"MON_WIFI_1".to_vec() })),
        );
        self.settings.insert(wired.into(), None);
    }

    /// Synthesized (nothing was connected during the recording): the
    /// recorded headset connected, its battery at 72 %, and a second
    /// connected device, ClavierBT, with no battery.
    pub fn connect_bluetooth(&mut self) {
        let headset = self.bluez.get_mut("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02").expect("recorded headset");
        headset.get_mut("org.bluez.Device1").expect("Device1").0.insert("Connected".into(), Prop::Bool(true));
        headset.insert("org.bluez.Battery1".into(), Props([("Percentage".to_string(), Prop::Int(72))].into()));
        let keyboard = Props(
            [
                ("Address".to_string(), Prop::Str("AA:BB:CC:DD:EE:04".into())),
                ("Alias".to_string(), Prop::Str("ClavierBT".into())),
                ("Connected".to_string(), Prop::Bool(true)),
            ]
            .into(),
        );
        self.bluez.insert("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_04".into(), [("org.bluez.Device1".to_string(), keyboard)].into());
    }

    /// A device BlueZ has seen while scanning, unpaired and unconnected: named `alias` (its `Name`
    /// too), with the `rssi` of its last advertisement when it had one. Fictional.
    pub fn nearby(&mut self, path: &str, alias: &str, rssi: Option<i64>) {
        let mut p = BTreeMap::from([
            ("Name".to_string(), Prop::Str(alias.into())),
            ("Alias".to_string(), Prop::Str(alias.into())),
            ("Paired".to_string(), Prop::Bool(false)),
            ("Trusted".to_string(), Prop::Bool(false)),
            ("Connected".to_string(), Prop::Bool(false)),
            ("Adapter".to_string(), Prop::Path("/org/bluez/hci0".into())),
        ]);
        if let Some(r) = rssi {
            p.insert("RSSI".into(), Prop::Int(r));
        }
        self.bluez.insert(path.into(), [("org.bluez.Device1".to_string(), Props(p))].into());
    }
}
