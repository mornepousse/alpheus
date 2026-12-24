//! The fake NetworkManager of the private-bus tests: its names and paths, the access points, the
//! saved profiles and the VPNs it serves, and the signals it sends.

use super::*;

/// NetworkManager's well-known name.
pub const NM_NAME: &str = "org.freedesktop.NetworkManager";
/// Fictional profiles' uuids: a saved network, and the one a failed attempt makes.
pub const UUID_HOME: &str = "11111111-2222-4333-8444-555555555555";
pub const UUID_NEW: &str = "22222222-3333-4444-8555-666666666666";
pub const NM_WIFI_DEVICE: &str = "/org/freedesktop/NetworkManager/Devices/2";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_ROOT: &str = "org.freedesktop.NetworkManager";
const NM_WIRED_DEVICE: &str = "/org/freedesktop/NetworkManager/Devices/1";
const NM_ACTIVE: &str = "/org/freedesktop/NetworkManager/ActiveConnection/1";
const NM_SETTINGS: &str = "/org/freedesktop/NetworkManager/Settings";
const NM_ACTIVE_IFACE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const NM_DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const NM_WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const NM_ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";

/// The access point `n`'s path (from 1, in the order `FakeNetworkManager::serve` was given).
pub fn nm_ap_path(n: usize) -> String {
    format!("/org/freedesktop/NetworkManager/AccessPoint/{n}")
}

fn nm_settings_path(n: usize) -> String {
    format!("/org/freedesktop/NetworkManager/Settings/{n}")
}

/// The uuid of the fake VPN `n` (from 1).
pub fn vpn_uuid(n: usize) -> String {
    format!("aaaaaaaa-0000-4000-8000-{n:012}")
}

fn nm_active_vpn_path(n: usize) -> String {
    format!("/org/freedesktop/NetworkManager/ActiveConnection/{}", 100 + n)
}

/// A fictional VPN profile: a plugin's (`wireguard` false) or a WireGuard tunnel; `asks`: a secret
/// is asked at connection time (a flag in its settings, never a secret).
#[derive(Debug, Clone)]
pub struct FakeVpn {
    pub name: String,
    pub wireguard: bool,
    pub asks: bool,
}

/// A fictional access point (`psk`: WPA2 personal; else open).
#[derive(Debug, Clone)]
pub struct FakeAp {
    pub ssid: String,
    pub strength: u8,
    pub psk: bool,
}

impl FakeAp {
    pub fn new(ssid: &str, strength: u8, psk: bool) -> FakeAp {
        FakeAp { ssid: ssid.into(), strength, psk }
    }
}

/// What a test changes on the fake NetworkManager; each emits the signal NetworkManager would.
pub enum NmChange {
    /// WirelessEnabled, and the root's PropertiesChanged.
    Radio(bool),
    /// The Wi-Fi device's State (NMDeviceState), and the root's PropertiesChanged on
    /// ActiveConnections, as an activation starting or ending sends.
    DeviceState(u32),
    /// The access point `n` (from 1) at `strength`, and its PropertiesChanged.
    Strength(usize, u8),
    /// One more access point, and the device's AccessPointAdded.
    AddAp(FakeAp),
    /// One more saved Wi-Fi profile (uuid, SSID), and Settings' NewConnection.
    AddSaved(String, String),
    /// On access point `n` under the profile `uuid` (State 100), or on none (State 30); the root's
    /// PropertiesChanged.
    Connect(Option<(usize, String)>),
    /// The VPN `n` (from 1)'s active connection set at a State, or removed (None); then the root's
    /// PropertiesChanged on ActiveConnections and, when set, that connection's on State.
    Vpn(usize, Option<u32>),
}

struct NmState {
    radio: bool,
    device: u32,
    active: Option<(usize, String)>,
    aps: Vec<FakeAp>,
    saved: Vec<(String, String)>,
    vpns: Vec<FakeVpn>,
    /// The VPNs with an active connection: (n, State).
    vpn_active: Vec<(usize, u32)>,
}

/// A NetworkManager on a private bus (test code only): owns its name, answers the bar's reads (the
/// root, GetDevices with a wired device first, the Wi-Fi device, its access points, the active
/// connection, ListConnections, GetSettings without any secret), records every call, and emits
/// what a test changes. Dropped: its connection closes.
pub struct FakeNetworkManager {
    tx: Option<mpsc::Sender<NmChange>>,
    thread: Option<thread::JoinHandle<()>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl FakeNetworkManager {
    pub fn serve(bus: &PrivateBus, aps: Vec<FakeAp>, saved: Vec<(String, String)>) -> FakeNetworkManager {
        Self::serve_with(bus, aps, saved, vec![])
    }

    /// As `serve`, with VPN profiles saved after the Wi-Fi ones (`Settings/<saved.len() + n>`, uuid
    /// `vpn_uuid(n)`, `timestamp` n).
    pub fn serve_with(bus: &PrivateBus, aps: Vec<FakeAp>, saved: Vec<(String, String)>, vpns: Vec<FakeVpn>) -> FakeNetworkManager {
        let peer = Peer::connect(bus);
        peer.own(NM_NAME);
        let (tx, rx) = mpsc::channel::<NmChange>();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let record = calls.clone();
        let mut st = NmState { radio: true, device: 30, active: None, aps, saved, vpns, vpn_active: Vec::new() };
        let thread = thread::spawn(move || {
            loop {
                match rx.try_recv() {
                    Ok(c) => {
                        for m in st.change(c) {
                            let _ = peer.channel.send(m);
                        }
                        peer.channel.flush();
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
                match peer.channel.blocking_pop_message(Duration::from_millis(20)) {
                    Ok(Some(call)) if call.msg_type() == dbus::message::MessageType::MethodCall => {
                        let reply = st.answer(&call, &record);
                        let _ = peer.channel.send(reply);
                        peer.channel.flush();
                    }
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
        });
        FakeNetworkManager { tx: Some(tx), thread: Some(thread), calls }
    }

    pub fn change(&self, c: NmChange) {
        if let Some(tx) = &self.tx {
            tx.send(c).unwrap();
        }
    }

    /// Every call received: "GetAll <path> <interface>", or "<member> <path>".
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Drop for FakeNetworkManager {
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// An `ao` value inside a property: `{"type":"ao","data":[…]}`.
fn paths_value(paths: &[String]) -> String {
    let quoted: Vec<String> = paths.iter().map(|p| format!("\"{p}\"")).collect();
    format!(r#"{{"type":"ao","data":[{}]}}"#, quoted.join(","))
}

/// An `ao` reply (one argument): `{"type":"ao","data":[[…]]}`.
fn paths_json(paths: &[String]) -> String {
    let quoted: Vec<String> = paths.iter().map(|p| format!("\"{p}\"")).collect();
    format!(r#"{{"type":"ao","data":[[{}]]}}"#, quoted.join(","))
}

fn ssid_json(ssid: &str) -> String {
    let bytes: Vec<String> = ssid.bytes().map(|b| b.to_string()).collect();
    format!(r#"{{"type":"ay","data":[{}]}}"#, bytes.join(","))
}

fn nm_signal(path: &str, interface: &str, member: &str, object: &str) -> dbus::Message {
    let mut m = dbus::Message::new_signal(path, interface, member).unwrap();
    busctl_wire::push_reply(&mut m, &format!(r#"{{"type":"o","data":["{object}"]}}"#));
    m
}

fn nm_changed(path: &str, interface: &str, changed: &str) -> dbus::Message {
    let mut m = dbus::Message::new_signal(path, "org.freedesktop.DBus.Properties", "PropertiesChanged").unwrap();
    busctl_wire::push_reply(&mut m, &format!(r#"{{"type":"s","data":["{interface}"]}}"#));
    busctl_wire::push_reply(&mut m, &format!(r#"{{"type":"a{{sv}}","data":[{{{changed}}}]}}"#));
    busctl_wire::push_reply(&mut m, r#"{"type":"as","data":[[]]}"#);
    m
}

impl NmState {
    fn active_connections(&self) -> String {
        let mut paths: Vec<String> = self.active.iter().map(|_| NM_ACTIVE.to_string()).collect();
        paths.extend(self.vpn_active.iter().map(|(n, _)| nm_active_vpn_path(*n)));
        let quoted: Vec<String> = paths.iter().map(|p| format!("\"{p}\"")).collect();
        let list = format!("[{}]", quoted.join(","));
        format!(r#""ActiveConnections":{{"type":"ao","data":{list}}}"#)
    }

    fn root(&self) -> String {
        let primary = if self.active.is_some() { NM_ACTIVE } else { "/" };
        format!(
            r#"{{"type":"a{{sv}}","data":[{{"WirelessEnabled":{{"type":"b","data":{}}},{},"PrimaryConnection":{{"type":"o","data":"{primary}"}},"Connectivity":{{"type":"u","data":4}}}}]}}"#,
            self.radio,
            self.active_connections()
        )
    }

    fn ap(&self, n: usize) -> Option<String> {
        let a = self.aps.get(n.checked_sub(1)?)?;
        let (flags, rsn) = if a.psk { (1, 0x188) } else { (0, 0) };
        Some(format!(
            r#"{{"type":"a{{sv}}","data":[{{"Ssid":{},"Strength":{{"type":"y","data":{}}},"Flags":{{"type":"u","data":{flags}}},"WpaFlags":{{"type":"u","data":0}},"RsnFlags":{{"type":"u","data":{rsn}}},"HwAddress":{{"type":"s","data":"00:00:5E:00:53:{n:02X}"}}}}]}}"#,
            ssid_json(&a.ssid),
            a.strength
        ))
    }

    fn vpn_settings(&self, n: usize) -> Option<String> {
        let v = self.vpns.get(n.checked_sub(1)?)?;
        let (kind, secret) = match (v.wireguard, v.asks) {
            (true, true) => ("wireguard", r#","wireguard":{"private-key-flags":{"type":"u","data":1}}"#),
            (true, false) => ("wireguard", ""),
            (false, true) => (
                "vpn",
                r#","vpn":{"service-type":{"type":"s","data":"org.freedesktop.NetworkManager.openvpn"},"data":{"type":"a{ss}","data":{"password-flags":"1"}}}"#,
            ),
            (false, false) => ("vpn", ""),
        };
        Some(format!(
            r#"{{"type":"a{{sa{{sv}}}}","data":[{{"connection":{{"id":{{"type":"s","data":"{}"}},"uuid":{{"type":"s","data":"{}"}},"type":{{"type":"s","data":"{kind}"}},"timestamp":{{"type":"t","data":{n}}}}}{secret}}}]}}"#,
            v.name,
            vpn_uuid(n)
        ))
    }

    fn vpn_active_props(&self, n: usize) -> Option<String> {
        let v = self.vpns.get(n.checked_sub(1)?)?;
        let (_, state) = self.vpn_active.iter().find(|(i, _)| *i == n)?;
        let kind = if v.wireguard { "wireguard" } else { "vpn" };
        Some(format!(
            r#"{{"type":"a{{sv}}","data":[{{"Uuid":{{"type":"s","data":"{}"}},"Type":{{"type":"s","data":"{kind}"}},"State":{{"type":"u","data":{state}}},"Vpn":{{"type":"b","data":{}}}}}]}}"#,
            vpn_uuid(n),
            !v.wireguard
        ))
    }

    fn settings(&self, n: usize) -> Option<String> {
        if n > self.saved.len() {
            return self.vpn_settings(n - self.saved.len());
        }
        let (uuid, ssid) = self.saved.get(n.checked_sub(1)?)?;
        Some(format!(
            r#"{{"type":"a{{sa{{sv}}}}","data":[{{"connection":{{"id":{{"type":"s","data":"{ssid}"}},"uuid":{{"type":"s","data":"{uuid}"}},"type":{{"type":"s","data":"802-11-wireless"}}}},"802-11-wireless":{{"ssid":{},"mode":{{"type":"s","data":"infrastructure"}}}},"802-11-wireless-security":{{"key-mgmt":{{"type":"s","data":"wpa-psk"}}}}}}]}}"#,
            ssid_json(ssid)
        ))
    }

    fn answer(&self, call: &dbus::Message, calls: &Mutex<Vec<String>>) -> dbus::Message {
        let path = call.path().map(|p| p.to_string()).unwrap_or_default();
        let member = call.member().map(|m| m.to_string()).unwrap_or_default();
        let interface = call.read1::<&str>().ok().map(String::from).unwrap_or_default();
        calls.lock().unwrap().push(if member == "GetAll" { format!("GetAll {path} {interface}") } else { format!("{member} {path}") });
        let index = |prefix: &str| path.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok());
        let active_ap = self.active.as_ref().map_or_else(|| "/".to_string(), |(n, _)| nm_ap_path(*n));
        let json = match (member.as_str(), path.as_str(), interface.as_str()) {
            ("GetAll", NM_PATH, NM_ROOT) => Some(self.root()),
            ("GetAll", NM_ACTIVE, _) => self.active.as_ref().map(|(_, uuid)| {
                format!(
                    r#"{{"type":"a{{sv}}","data":[{{"Uuid":{{"type":"s","data":"{uuid}"}},"Type":{{"type":"s","data":"802-11-wireless"}},"State":{{"type":"u","data":2}},"Vpn":{{"type":"b","data":false}}}}]}}"#
                )
            }),
            ("GetAll", _, "org.freedesktop.NetworkManager.Connection.Active") => {
                index("/org/freedesktop/NetworkManager/ActiveConnection/").and_then(|n| self.vpn_active_props(n.checked_sub(100)?))
            }
            ("GetDevices", NM_PATH, _) => Some(paths_json(&[NM_WIRED_DEVICE.into(), NM_WIFI_DEVICE.into()])),
            ("GetAll", NM_WIRED_DEVICE, NM_DEVICE) => {
                Some(r#"{"type":"a{sv}","data":[{"DeviceType":{"type":"u","data":1},"State":{"type":"u","data":30}}]}"#.into())
            }
            ("GetAll", NM_WIFI_DEVICE, NM_DEVICE) => {
                let active = if self.active.is_some() { NM_ACTIVE } else { "/" };
                Some(format!(
                    r#"{{"type":"a{{sv}}","data":[{{"DeviceType":{{"type":"u","data":2}},"State":{{"type":"u","data":{}}},"ActiveConnection":{{"type":"o","data":"{active}"}}}}]}}"#,
                    self.device
                ))
            }
            ("GetAll", NM_WIFI_DEVICE, NM_WIRELESS) => {
                let listed = paths_value(&(1..=self.aps.len()).map(nm_ap_path).collect::<Vec<_>>());
                Some(format!(r#"{{"type":"a{{sv}}","data":[{{"ActiveAccessPoint":{{"type":"o","data":"{active_ap}"}},"AccessPoints":{listed}}}]}}"#))
            }
            ("GetAll", _, NM_ACCESS_POINT) => index("/org/freedesktop/NetworkManager/AccessPoint/").and_then(|n| self.ap(n)),
            ("ListConnections", NM_SETTINGS, _) => {
                Some(paths_json(&(1..=self.saved.len() + self.vpns.len()).map(nm_settings_path).collect::<Vec<_>>()))
            }
            ("GetSettings", _, _) => index("/org/freedesktop/NetworkManager/Settings/").and_then(|n| self.settings(n)),
            _ => None,
        };
        match json {
            Some(j) => {
                let mut r = call.method_return();
                busctl_wire::push_reply(&mut r, &j);
                r
            }
            None => call.error(&"org.freedesktop.DBus.Error.UnknownObject".into(), c"not in the fake NetworkManager"),
        }
    }

    fn change(&mut self, c: NmChange) -> Vec<dbus::Message> {
        match c {
            NmChange::Radio(on) => {
                self.radio = on;
                vec![nm_changed(NM_PATH, NM_ROOT, &format!(r#""WirelessEnabled":{{"type":"b","data":{on}}}"#))]
            }
            NmChange::DeviceState(s) => {
                self.device = s;
                vec![nm_changed(NM_PATH, NM_ROOT, &self.active_connections())]
            }
            NmChange::Strength(n, s) => {
                if let Some(a) = n.checked_sub(1).and_then(|i| self.aps.get_mut(i)) {
                    a.strength = s;
                }
                vec![nm_changed(&nm_ap_path(n), NM_ACCESS_POINT, &format!(r#""Strength":{{"type":"y","data":{s}}}"#))]
            }
            NmChange::AddAp(a) => {
                self.aps.push(a);
                vec![nm_signal(NM_WIFI_DEVICE, NM_WIRELESS, "AccessPointAdded", &nm_ap_path(self.aps.len()))]
            }
            NmChange::AddSaved(uuid, ssid) => {
                self.saved.push((uuid, ssid));
                vec![nm_signal(
                    NM_SETTINGS,
                    "org.freedesktop.NetworkManager.Settings",
                    "NewConnection",
                    &nm_settings_path(self.saved.len()),
                )]
            }
            NmChange::Connect(to) => {
                self.device = if to.is_some() { 100 } else { 30 };
                self.active = to;
                vec![nm_changed(NM_PATH, NM_ROOT, &self.active_connections())]
            }
            NmChange::Vpn(n, state) => {
                self.vpn_active.retain(|(i, _)| *i != n);
                if let Some(s) = state {
                    self.vpn_active.push((n, s));
                }
                let mut out = vec![nm_changed(NM_PATH, NM_ROOT, &self.active_connections())];
                if let Some(s) = state {
                    out.push(nm_changed(&nm_active_vpn_path(n), NM_ACTIVE_IFACE, &format!(r#""State":{{"type":"u","data":{s}}}"#)));
                }
                out
            }
        }
    }
}
