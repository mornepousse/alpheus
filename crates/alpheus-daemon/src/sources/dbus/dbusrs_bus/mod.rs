//! The system bus through dbus-rs (the `dbus` crate over libdbus, its
//! blocking `Channel`): the ONLY file of the daemon that knows the D-Bus
//! library (tests/guardrails.rs). One connection, on the D-Bus thread, and
//! no thread of its own (libdbus has none): a method call waits for its
//! reply at most `TIMEOUT`, `next_signal` sleeps on the socket with no
//! timeout at all — nothing wakes the thread while the bus is quiet.
//! Replies are read in place with libdbus's iterators: a type the bar
//! doesn't read is skipped, never decoded.
//!
//! Never:
//! - let the library out of this file: `d_bus_is_confined_to_sources_and_read_only` names the six
//!   files that may know it, and this is the only reader among them;
//! - build a call outside `Method`: every one goes through `message` and `call`, which the counts
//!   of that guardrail pin (one `send_with_reply_and_block`, one `new_method_call`, one `.send(`,
//!   one `.error(`);
//! - hear a signal that has a destination: only a broadcast, which a rule matched, is read
//!   (`broadcast`; docs/decisions.md, "A system-bus signal is heard only when it is a broadcast");
//! - request a name, add a match rule outside the pinned list, or serve a method: the daemon is a
//!   client here, and the one reply it builds is the refusal of a call to the bar.
//!
//! See: docs/ARCHITECTURE.md ("Sources: what feeds the loop"), docs/features/quick-settings.md
//! (what the panel reads through this), docs/features/failed.md.

use super::props::{Objects, Prop, Props};
use super::tap::Wake;
use super::{BUS_DRIVER, BUS_DRIVER_PATH, Bus, Domain, OBJECT_MANAGER, PROPERTIES, Signal, UPOWER, bluez, network};
use super::{units, vpn, wifi};
use crate::sources::dbus::upower::PATH as UPOWER_PATH;
use alpheus_sources::system::Saved;
use dbus::Message;
use dbus::arg::{ArgType, Iter};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::strings::{BusName, ErrorName, Interface, Path, Signature};
use std::collections::BTreeMap;
use std::io;
use std::os::fd::RawFd;
use std::sync::Arc;
use std::time::Duration;

/// A service that doesn't answer blocks this thread at most this long.
pub const TIMEOUT: Duration = Duration::from_secs(2);
/// The most dictionaries kept from an `aa{sv}` (power-profiles-daemon offers three profiles).
pub const MAX_DICTS: usize = 16;

/// Every method the daemon may call: reads, and the subscription to signals (AddMatch, RemoveMatch
/// for the Wi-Fi detail's rules, systemd's `Subscribe`); `Hello` is libdbus's own, sent once when
/// connecting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    GetNameOwner,
    /// The one activation the daemon ever asks for, and of UPower alone (`message` refuses any
    /// other name): the battery is only wanted when it is there, and UPower is only
    /// D-Bus-activated on some systems.
    StartServiceByName,
    AddMatch,
    RemoveMatch,
    GetAll,
    GetManagedObjects,
    EnumerateDevices,
    GetDevices,
    ListConnections,
    GetSettings,
    /// `Properties.Get`, for systemd's Manager `NFailedUnits` alone (`message` refuses any other).
    Get,
    /// systemd's `Manager.Subscribe`, for its one object alone (`message` refuses any other).
    Subscribe,
}

impl Method {
    pub const ALL: [Method; 12] = [
        Method::GetNameOwner,
        Method::StartServiceByName,
        Method::AddMatch,
        Method::RemoveMatch,
        Method::GetAll,
        Method::GetManagedObjects,
        Method::EnumerateDevices,
        Method::GetDevices,
        Method::ListConnections,
        Method::GetSettings,
        Method::Get,
        Method::Subscribe,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Method::GetNameOwner => "GetNameOwner",
            Method::StartServiceByName => "StartServiceByName",
            Method::AddMatch => "AddMatch",
            Method::RemoveMatch => "RemoveMatch",
            Method::GetAll => "GetAll",
            Method::GetManagedObjects => "GetManagedObjects",
            Method::EnumerateDevices => "EnumerateDevices",
            Method::GetDevices => "GetDevices",
            Method::ListConnections => "ListConnections",
            Method::GetSettings => "GetSettings",
            Method::Get => "Get",
            Method::Subscribe => "Subscribe",
        }
    }

    fn interface(self) -> &'static str {
        match self {
            Method::GetNameOwner | Method::StartServiceByName | Method::AddMatch | Method::RemoveMatch => BUS_DRIVER,
            Method::GetAll | Method::Get => PROPERTIES,
            Method::Subscribe => units::MANAGER,
            Method::GetManagedObjects => OBJECT_MANAGER,
            Method::EnumerateDevices => UPOWER,
            Method::GetDevices => network::INTERFACE,
            Method::ListConnections => wifi::SETTINGS,
            Method::GetSettings => wifi::CONNECTION,
        }
    }
}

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

/// D-Bus errors meaning "nothing there": the service or the object is gone (or a match rule, on
/// a RemoveMatch).
const ABSENT: [&str; 5] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.MatchRuleNotFound",
];

/// Of ABSENT, the service itself gone (`super::service_gone`).
const SERVICE_GONE: [&str; 2] = ["org.freedesktop.DBus.Error.ServiceUnknown", "org.freedesktop.DBus.Error.NameHasNoOwner"];

pub fn kind_of(error_name: &str) -> io::ErrorKind {
    if ABSENT.contains(&error_name) { io::ErrorKind::NotFound } else { io::ErrorKind::Other }
}

fn unexpected(what: &str) -> io::Error {
    io::Error::other(format!("unexpected reply: {what}"))
}

/// A failed call, by the D-Bus error libdbus reports: an absence
/// (`kind_of`), a timeout (`NoReply`), the connection gone
/// (`Disconnected`), or anything else — an outage.
fn error(e: dbus::Error) -> io::Error {
    let name = e.name().unwrap_or("");
    let text = format!("{name}: {}", e.message().unwrap_or(""));
    if SERVICE_GONE.contains(&name) {
        return super::service_gone(text);
    }
    let kind = match name {
        "org.freedesktop.DBus.Error.NoReply" | "org.freedesktop.DBus.Error.Timeout" => io::ErrorKind::TimedOut,
        "org.freedesktop.DBus.Error.Disconnected" => io::ErrorKind::UnexpectedEof,
        // A profile NetworkManager will not show this user (GetSettings): not ours.
        "org.freedesktop.NetworkManager.Settings.PermissionDenied" => io::ErrorKind::PermissionDenied,
        // GetAll of an interface the object no longer has (BlueZ, after InterfacesRemoved): the
        // interface is gone, which `bt.rs` reads as the device gone. Never logged as an absence.
        "org.freedesktop.DBus.Error.InvalidArgs" => io::ErrorKind::InvalidInput,
        _ => kind_of(name),
    };
    io::Error::new(kind, text)
}

/// A failed call's outcome, `error` reduced further by whether the
/// connection itself is still there afterwards. A disconnect while a call
/// is outstanding can complete it with `NoReply` — the same error name a
/// silent-but-alive service's timeout also uses (`errors_are_told_by_their_name`)
/// — which `error` alone would read back as `TimedOut`, an outage
/// `read_all` would blame on just that one domain (`Outage::Domain`).
/// `connected` wins over the error's own name: not connected always means
/// `UnexpectedEof`, so `read_all` reports `Outage::Bus` instead — the
/// whole state is stale, not just this call's.
fn call_error(e: dbus::Error, connected: bool) -> io::Error {
    if connected { error(e) } else { io::Error::new(io::ErrorKind::UnexpectedEof, "system bus closed mid-call") }
}

/// The signature of the argument at `it`, `None` past the last one: dbus
/// 0.9.12's `Iter::signature` panics there (`Signature::new("").unwrap()` on
/// an empty string) — an empty or short body, which any local process may
/// send the bar as a unicast signal. Returns the `Signature` itself, not a
/// `String`: comparing it against a literal (`sig(it).as_deref() ==
/// Some("a{sv}")`) goes through its `Deref<Target = str>`, no copy beyond
/// the one `Iter::signature` already makes.
pub(crate) fn sig(it: &mut Iter<'_>) -> Option<Signature<'static>> {
    if it.arg_type() == ArgType::Invalid { None } else { Some(it.signature()) }
}

/// A `Path`'s string, with the one allocation `into_cstring` already makes
/// (`Path::to_string()` goes through `Display`, which copies again).
fn path_string(p: Path<'_>) -> String {
    p.into_cstring().into_string().unwrap_or_default()
}

/// One property (`v` points inside its variant), reduced to what the bar
/// reads (same mapping as the busctl fixtures' `props::busctl`): only these
/// types are ever decoded.
pub fn prop(v: &mut Iter<'_>) -> Prop {
    let int = |n: Option<i64>| n.map(Prop::Int).unwrap_or(Prop::Other);
    match v.arg_type() {
        ArgType::Boolean => v.get::<bool>().map(Prop::Bool).unwrap_or(Prop::Other),
        ArgType::Byte => int(v.get::<u8>().map(i64::from)),
        ArgType::Int16 => int(v.get::<i16>().map(i64::from)),
        ArgType::UInt16 => int(v.get::<u16>().map(i64::from)),
        ArgType::Int32 => int(v.get::<i32>().map(i64::from)),
        ArgType::UInt32 => int(v.get::<u32>().map(i64::from)),
        ArgType::Int64 => int(v.get::<i64>()),
        ArgType::UInt64 => int(v.get::<u64>().and_then(|n| i64::try_from(n).ok())),
        ArgType::Double => v.get::<f64>().map(Prop::Float).unwrap_or(Prop::Other),
        ArgType::String => v.get::<&str>().map(|s| Prop::Str(s.to_string())).unwrap_or(Prop::Other),
        ArgType::ObjectPath => v.get::<Path>().map(|p| Prop::Path(path_string(p))).unwrap_or(Prop::Other),
        ArgType::Array => match sig(v).as_deref() {
            Some("ao") => v.get::<Vec<Path>>().map(|ps| Prop::Paths(ps.into_iter().map(path_string).collect())).unwrap_or(Prop::Other),
            Some("ay") => v.get::<&[u8]>().map(|b| Prop::Bytes(b.to_vec())).unwrap_or(Prop::Other),
            Some("aa{sv}") => dicts(v),
            _ => Prop::Other,
        },
        ArgType::Variant => v.recurse(ArgType::Variant).map(|mut inner| prop(&mut inner)).unwrap_or(Prop::Other),
        _ => Prop::Other,
    }
}

/// `a{sv}` at `it`: each property, inserted directly into the map (no
/// intermediate `Vec`).
fn props(it: &mut Iter<'_>) -> io::Result<Props> {
    if sig(it).as_deref() != Some("a{sv}") {
        return Err(unexpected("not a{sv}"));
    }
    let mut out = BTreeMap::new();
    let Some(mut entries) = it.recurse(ArgType::Array) else { return Ok(Props(out)) };
    while let Some(mut entry) = entries.recurse(ArgType::DictEntry) {
        let key: &str = entry.read().map_err(|e| unexpected(&e.to_string()))?;
        let mut value = entry.recurse(ArgType::Variant).ok_or_else(|| unexpected("a property without a variant"))?;
        out.insert(key.to_string(), prop(&mut value));
        entries.next();
    }
    Ok(Props(out))
}

/// `aa{sv}` at `v`: each dictionary read as `props` reads a GetAll reply, at most MAX_DICTS; one
/// that does not parse makes the whole value `Other` (never read).
fn dicts(v: &mut Iter<'_>) -> Prop {
    let Some(mut items) = v.recurse(ArgType::Array) else { return Prop::Other };
    let mut out = Vec::new();
    while out.len() < MAX_DICTS && items.arg_type() != ArgType::Invalid {
        match props(&mut items) {
            Ok(p) => out.push(p),
            Err(_) => return Prop::Other,
        }
        items.next();
    }
    Prop::Dicts(out)
}

/// A `GetAll` reply (`a{sv}`).
pub fn get_all_reply(m: &Message) -> io::Result<Props> {
    props(&mut m.iter_init())
}

/// A `GetManagedObjects` reply (`a{oa{sa{sv}}}`), keeping only the
/// interfaces the readers (bluez.rs) ever look at: Introspectable, Media1,
/// LEAdvertisingManager1… are skipped, never decoded.
pub fn objects_reply(m: &Message) -> io::Result<Objects> {
    const READ: [&str; 3] = [bluez::ADAPTER, bluez::DEVICE, bluez::BATTERY];
    let mut it = m.iter_init();
    if sig(&mut it).as_deref() != Some("a{oa{sa{sv}}}") {
        return Err(unexpected("not a{oa{sa{sv}}}"));
    }
    let mut objects = Objects::new();
    let Some(mut paths) = it.recurse(ArgType::Array) else { return Ok(objects) };
    while let Some(mut entry) = paths.recurse(ArgType::DictEntry) {
        let path: Path = entry.read().map_err(|e| unexpected(&e.to_string()))?;
        let mut read = BTreeMap::new();
        if let Some(mut interfaces) = entry.recurse(ArgType::Array) {
            while let Some(mut i) = interfaces.recurse(ArgType::DictEntry) {
                let name: &str = i.read().map_err(|e| unexpected(&e.to_string()))?;
                if READ.contains(&name) {
                    read.insert(name.to_string(), props(&mut i)?);
                }
                interfaces.next();
            }
        }
        objects.insert(path_string(path), read);
        paths.next();
    }
    Ok(objects)
}

/// A reply carrying object paths (`ao`): `EnumerateDevices`. The signature
/// is checked first: dbus 0.9.12's `Vec<T>::get` stops silently at the
/// first mismatching element, so a reply typed `as`/`ai`/`a{sv}`… would
/// otherwise read back as "no devices" instead of the outage it is.
pub fn paths_reply(m: &Message) -> io::Result<Vec<String>> {
    let mut it = m.iter_init();
    if sig(&mut it).as_deref() != Some("ao") {
        return Err(unexpected("not ao"));
    }
    let v: Vec<Path> = it.read().map_err(|e| unexpected(&e.to_string()))?;
    Ok(v.into_iter().map(path_string).collect())
}

/// The most `vpn.data` entries walked in one profile: more is no plugin's.
const MAX_VPN_DATA: usize = 256;

/// A `GetSettings` reply (`a{sa{sv}}`) as a Wi-Fi profile (`wifi::saved_wifi`) or a VPN one
/// (`vpn::saved_vpn`): the `connection`, `802-11-wireless`, `wireguard` and `vpn` settings are
/// read, every other one skipped. Of `wireguard` only `private-key-flags`, of `vpn` only the
/// `data` entries named `*-flags`, are decoded: whether a secret is asked, never a secret (nor any
/// other value: skipped, never kept). NetworkManager gives secrets only through GetSecrets, never called.
pub fn settings_reply(m: &Message) -> io::Result<Option<Saved>> {
    let mut it = m.iter_init();
    if sig(&mut it).as_deref() != Some("a{sa{sv}}") {
        return Err(unexpected("not a{sa{sv}}"));
    }
    let (mut connection, mut wireless, mut asks) = (None, None, false);
    if let Some(mut settings) = it.recurse(ArgType::Array) {
        while let Some(mut entry) = settings.recurse(ArgType::DictEntry) {
            let name: &str = entry.read().map_err(|e| unexpected(&e.to_string()))?;
            match name {
                "connection" => connection = Some(props(&mut entry)?),
                "802-11-wireless" => wireless = Some(props(&mut entry)?),
                "wireguard" => asks |= secret_flags(&mut entry, |k| k == "private-key-flags", false)?,
                "vpn" => asks |= secret_flags(&mut entry, |k| k == "data", true)?,
                _ => {}
            }
            settings.next();
        }
    }
    Ok(match (wifi::saved_wifi(connection.as_ref(), wireless.as_ref()), vpn::saved_vpn(connection.as_ref(), asks)) {
        (Some(w), _) => Some(Saved::Wifi(w)),
        (None, Some(v)) => Some(Saved::Vpn(v)),
        (None, None) => None,
    })
}

/// Whether a setting (`a{sv}` at `it`) asks for a secret: for `wireguard`, the one key `want`
/// accepts, a `u`; for `vpn` (`nested`), the `a{ss}` under `data`, each `*-flags` value a decimal
/// string. Only those values are read; the others are skipped.
fn secret_flags(it: &mut Iter<'_>, want: impl Fn(&str) -> bool, nested: bool) -> io::Result<bool> {
    if sig(it).as_deref() != Some("a{sv}") {
        return Err(unexpected("not a{sv}"));
    }
    let mut asks = false;
    let Some(mut entries) = it.recurse(ArgType::Array) else { return Ok(false) };
    while let Some(mut entry) = entries.recurse(ArgType::DictEntry) {
        let key: &str = entry.read().map_err(|e| unexpected(&e.to_string()))?;
        if want(key) {
            let mut value = entry.recurse(ArgType::Variant).ok_or_else(|| unexpected("a setting without a variant"))?;
            if nested {
                if sig(&mut value).as_deref() == Some("a{ss}") {
                    asks |= data_flags(&mut value);
                }
            } else if let Prop::Int(n) = prop(&mut value) {
                asks |= u32::try_from(n).is_ok_and(vpn::secret_asked);
            }
        }
        entries.next();
    }
    Ok(asks)
}

/// `vpn.data` (`a{ss}` at `it`): true when one `*-flags` value asks for a secret.
fn data_flags(it: &mut Iter<'_>) -> bool {
    let mut asks = false;
    let Some(mut pairs) = it.recurse(ArgType::Array) else { return false };
    let mut walked = 0;
    while walked < MAX_VPN_DATA {
        let Some(mut pair) = pairs.recurse(ArgType::DictEntry) else { break };
        if let Some(key) = pair.get::<&str>()
            && key.ends_with("-flags")
        {
            pair.next();
            if let Some(n) = pair.get::<&str>().and_then(|v| v.parse::<u32>().ok()) {
                asks |= vpn::secret_asked(n);
            }
        }
        walked += 1;
        pairs.next();
    }
    asks
}

/// The keys of the `a{sv}` (or `a{sa{sv}}`) at `it`, values skipped.
fn keys(it: &mut Iter<'_>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(mut entries) = it.recurse(ArgType::Array) {
        while let Some(mut entry) = entries.recurse(ArgType::DictEntry) {
            if let Some(k) = entry.get::<&str>() {
                out.push(k.to_string());
            }
            entries.next();
        }
    }
    out
}

/// What `Signal::domain` needs from a received signal: its path, interface
/// and member, and the first string argument (the object path of an
/// `InterfacesAdded` or `InterfacesRemoved`) and the names of the few
/// members it reads. A body that doesn't parse gives nothing (the signal
/// counts). Changed values are never decoded.
pub fn signal(m: &Message) -> Signal {
    let member = m.member().map(|x| x.to_string()).unwrap_or_default();
    let mut it = m.iter_init();
    let (arg0, names) = match member.as_str() {
        "NameOwnerChanged" => (it.get::<&str>().map(String::from), Vec::new()),
        "PropertiesChanged" if sig(&mut it).as_deref() == Some("s") => {
            let interface = it.get::<&str>().map(String::from);
            it.next();
            if sig(&mut it).as_deref() != Some("a{sv}") {
                (None, Vec::new())
            } else {
                let mut names = keys(&mut it);
                it.next();
                names.extend(it.get::<Vec<String>>().unwrap_or_default());
                (interface, names)
            }
        }
        "InterfacesAdded" if sig(&mut it).as_deref() == Some("o") => {
            let at = it.get::<Path>().map(path_string);
            it.next();
            (at, if sig(&mut it).as_deref() == Some("a{sa{sv}}") { keys(&mut it) } else { Vec::new() })
        }
        "InterfacesRemoved" => match m.read2::<Path, Vec<String>>() {
            Ok((p, names)) => (Some(path_string(p)), names),
            Err(_) => (None, Vec::new()),
        },
        // logind's bool argument, kept as "true"/"false": `Signal::is_wake` reads it.
        "PrepareForSleep" => (it.get::<bool>().map(|b| b.to_string()), Vec::new()),
        _ => (None, Vec::new()),
    };
    Signal {
        path: m.path().map(|p| p.to_string()).unwrap_or_default(),
        interface: m.interface().map(|i| i.to_string()).unwrap_or_default(),
        member,
        arg0,
        names,
    }
}

/// Whether a signal was broadcast, as every signal of a service the rules name is. One with a
/// destination (a unicast to the bar's unique name) is delivered whatever the match rules say, and
/// the bus's default policy lets any local user send one: it is dropped here, never read.
fn broadcast(m: &Message) -> bool {
    m.destination().is_none()
}

/// The message of a call, never allowed to auto-start its destination: a
/// second lock on D-Bus activation, besides calling unique names only.
/// `Message::new_method_call` takes its arguments through `Into<BusName>` /
/// `Into<Path>` / `Into<Interface>`, whose `&str` impl *unwraps* (dbus-rs
/// 0.9.12, `strings.rs`): validating here first turns a malformed
/// `destination` or `path` into an `io::Error`, never a panic of the D-Bus
/// thread.
pub fn message(destination: &str, path: &str, m: Method, arg: Option<&str>) -> io::Result<Message> {
    let at_manager = path == units::PATH;
    let destination = BusName::new(destination).map_err(io::Error::other)?;
    let path = Path::new(path).map_err(io::Error::other)?;
    let interface = Interface::new(m.interface()).map_err(io::Error::other)?;
    let mut msg = Message::new_method_call(destination, path, interface, m.name()).map_err(io::Error::other)?;
    msg.set_auto_start(false);
    Ok(match (m, arg) {
        // One property of one object: systemd's failed-units count (the interface argument is
        // the Manager's, fixed here), never any other, never `GetAll`.
        (Method::Get, Some(p)) if p == units::PROPERTY && at_manager => msg.append2(units::MANAGER, p),
        (Method::Get, _) => return Err(io::Error::other("Get: systemd's NFailedUnits only")),
        (Method::Subscribe, None) if at_manager => msg,
        (Method::Subscribe, _) => return Err(io::Error::other("Subscribe: systemd's Manager only")),
        // Flags 0; UPower is the only service this call may name.
        (Method::StartServiceByName, Some(a)) if a == UPOWER => msg.append2(a, 0u32),
        (Method::StartServiceByName, _) => return Err(io::Error::other("StartServiceByName: UPower only")),
        (_, Some(a)) => msg.append1(a),
        (_, None) => msg,
    })
}

/// A `Properties.Get` reply: one variant holding a `u`.
pub fn u32_reply(m: &Message) -> io::Result<u32> {
    let mut it = m.iter_init();
    if it.arg_type() != ArgType::Variant {
        return Err(unexpected("not a variant"));
    }
    let mut inner = it.recurse(ArgType::Variant).ok_or_else(|| unexpected("an empty variant"))?;
    if inner.arg_type() != ArgType::UInt32 {
        return Err(unexpected("not a u"));
    }
    inner.get::<u32>().ok_or_else(|| unexpected("a u that does not read"))
}

/// The answer to a method call addressed to the bar: nobody may call it.
pub fn refusal(call: &Message) -> Message {
    let name = ErrorName::from("org.freedesktop.DBus.Error.UnknownMethod");
    call.error(&name, c"the bar answers no call")
}

pub struct DbusRsBus {
    channel: Channel,
    /// The quick panel's taps, polled beside the bus's socket (`waking`); none: libdbus sleeps alone.
    wakes: Vec<Arc<dyn Wake>>,
    /// The bus's socket then each tap's, as `next_signal` polls them (one buffer, kept).
    fds: Vec<libc::pollfd>,
}

impl DbusRsBus {
    /// The system bus — libdbus reads `$DBUS_SYSTEM_BUS_ADDRESS`, else the
    /// standard socket — subscribed to the signals of `domains` only.
    pub fn system(domains: &[Domain]) -> io::Result<DbusRsBus> {
        Self::subscribe(Channel::get_private(BusType::System).map_err(error)?, domains)
    }

    /// The bus at `address` (tests: a private dbus-daemon).
    pub fn at(address: &str, domains: &[Domain]) -> io::Result<DbusRsBus> {
        let mut channel = Channel::open_private(address).map_err(error)?;
        channel.register().map_err(error)?;
        Self::subscribe(channel, domains)
    }

    /// Also wakes on `tap`'s word: `next_signal` then polls the bus's socket
    /// and every tap's together and returns `Signal::poke()` when the loop asks. A tap without its
    /// socket pair changes nothing.
    pub fn waking(mut self, tap: Arc<impl Wake + 'static>) -> DbusRsBus {
        if tap.wake_fd().is_some() {
            self.channel.set_watch_enabled(true);
            self.wakes.push(tap);
        }
        self
    }

    /// Also polls `tap`'s fd, which it may not have yet (the charge limit's acting connection has
    /// one only while a call is in flight): the bus's watch is always on, and `next_signal`
    /// asks the fd at each wait.
    pub fn waking_later(mut self, tap: Arc<impl Wake + 'static>) -> DbusRsBus {
        self.channel.set_watch_enabled(true);
        self.wakes.push(tap);
        self
    }

    /// Connecting and `Hello` are blocking (libdbus's own deadlines); then
    /// the match rules, each with `TIMEOUT`.
    fn subscribe(channel: Channel, domains: &[Domain]) -> io::Result<DbusRsBus> {
        let bus = DbusRsBus { channel, wakes: Vec::new(), fds: Vec::new() };
        for (_, rule) in MATCH_RULES.iter().filter(|(d, _)| domains.contains(d)) {
            bus.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::AddMatch, Some(rule))?;
        }
        // Not tied to one Domain: a resume re-reads every domain in `domains`.
        if !domains.is_empty() {
            bus.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::AddMatch, Some(LOGIN1_RULE))?;
        }
        Ok(bus)
    }

    /// This connection's unique name on the bus.
    // Test-only: used by `tests/dbus_private_bus.rs` to address a call at
    // the bar itself (a call it must refuse). No production code reads it.
    #[doc(hidden)]
    pub fn unique_name(&self) -> &str {
        self.channel.unique_name().unwrap_or("")
    }

    /// For tests only: the connection's socket, which the private bus test
    /// checks is close-on-exec (libdbus opens it with SOCK_CLOEXEC).
    // Test-only: see above.
    #[doc(hidden)]
    pub fn socket_fd(&mut self) -> RawFd {
        self.channel.set_watch_enabled(true);
        let fd = self.channel.watch().fd;
        // `waking`'s poll needs the watch: left on with a tap.
        if self.wakes.is_empty() {
            self.channel.set_watch_enabled(false);
        }
        fd
    }

    /// The only way out of this file: a `Method`, never a free method name.
    fn call(&self, destination: &str, path: &str, m: Method, arg: Option<&str>) -> io::Result<Message> {
        self.channel
            .send_with_reply_and_block(message(destination, path, m, arg)?, TIMEOUT)
            .map_err(|e| call_error(e, self.channel.is_connected()))
    }
}

impl Bus for DbusRsBus {
    fn owner(&mut self, service: &str) -> io::Result<Option<String>> {
        match self.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::GetNameOwner, Some(service)) {
            Ok(m) => m.read1::<&str>().map(|s| Some(s.to_string())).map_err(|e| unexpected(&e.to_string())),
            // NameHasNoOwner: nobody runs it — and asking the bus driver
            // never starts it.
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn start_upower(&mut self) -> io::Result<()> {
        self.call(BUS_DRIVER, BUS_DRIVER_PATH, Method::StartServiceByName, Some(UPOWER)).map(|_| ())
    }

    fn get_all(&mut self, destination: &str, path: &str, interface: &str) -> io::Result<Props> {
        get_all_reply(&self.call(destination, path, Method::GetAll, Some(interface))?)
    }

    fn managed_objects(&mut self, destination: &str) -> io::Result<Objects> {
        objects_reply(&self.call(destination, "/", Method::GetManagedObjects, None)?)
    }

    fn enumerate_devices(&mut self, destination: &str) -> io::Result<Vec<String>> {
        paths_reply(&self.call(destination, UPOWER_PATH, Method::EnumerateDevices, None)?)
    }

    fn get_u32(&mut self, destination: &str, path: &str, interface: &str, property: &str) -> io::Result<u32> {
        if interface != units::MANAGER {
            return Err(io::Error::other("Get: systemd's NFailedUnits only"));
        }
        u32_reply(&self.call(destination, path, Method::Get, Some(property))?)
    }

    fn subscribe_units(&mut self, destination: &str) -> io::Result<()> {
        self.call(destination, units::PATH, Method::Subscribe, None).map(|_| ())
    }

    fn get_devices(&mut self, destination: &str) -> io::Result<Vec<String>> {
        paths_reply(&self.call(destination, network::PATH, Method::GetDevices, None)?)
    }

    fn list_connections(&mut self, destination: &str) -> io::Result<Vec<String>> {
        paths_reply(&self.call(destination, wifi::SETTINGS_PATH, Method::ListConnections, None)?)
    }

    fn get_settings(&mut self, destination: &str, path: &str) -> io::Result<Option<Saved>> {
        settings_reply(&self.call(destination, path, Method::GetSettings, None)?)
    }

    fn match_rule(&mut self, rule: &str, add: bool) -> io::Result<()> {
        let m = if add { Method::AddMatch } else { Method::RemoveMatch };
        self.call(BUS_DRIVER, BUS_DRIVER_PATH, m, Some(rule)).map(|_| ())
    }

    fn next_signal(&mut self) -> io::Result<Signal> {
        let closed = || io::Error::new(io::ErrorKind::UnexpectedEof, "system bus closed");
        loop {
            while let Some(m) = self.channel.pop_message() {
                match m.msg_type() {
                    MessageType::Signal if m.interface().is_some_and(|i| &*i == "org.freedesktop.DBus.Local") => {
                        return Err(closed());
                    }
                    MessageType::Signal if !broadcast(&m) => {}
                    MessageType::Signal => return Ok(signal(&m)),
                    // Refused at once, never left queued (the queue would only grow).
                    MessageType::MethodCall if !m.get_no_reply() => {
                        let _ = self.channel.send(refusal(&m));
                    }
                    // A late reply (its call already timed out): dropped.
                    _ => {}
                }
            }
            if self.wakes.is_empty() {
                // None: asleep on the socket until the bus sends something.
                if self.channel.read_write(None).is_err() || !self.channel.is_connected() {
                    return Err(closed());
                }
                continue;
            }
            // Asleep on every socket: the bus's, and each quick panel tap's (no timeout: nothing
            // wakes the thread at rest). Then whatever the bus sent is read without waiting
            // (`read_write(0)`), and a word from the loop comes first.
            let w = self.channel.watch();
            let events = libc::POLLIN | if w.write { libc::POLLOUT } else { 0 };
            self.fds.clear();
            self.fds.push(libc::pollfd { fd: w.fd, events, revents: 0 });
            // A tap without an fd (yet) keeps its slot with fd -1, which `poll` ignores.
            self.fds.extend(self.wakes.iter().map(|t| libc::pollfd { fd: t.wake_fd().unwrap_or(-1), events: libc::POLLIN, revents: 0 }));
            alpheus_base::sys::poll(&mut self.fds, -1)?;
            if self.channel.read_write(Some(Duration::ZERO)).is_err() || !self.channel.is_connected() {
                return Err(closed());
            }
            let mut poked = false;
            for (slot, tap) in self.fds[1..].iter().zip(&self.wakes) {
                if slot.revents & libc::POLLIN != 0 {
                    tap.drain();
                    poked = true;
                }
            }
            if poked {
                return Ok(Signal::poke());
            }
        }
    }
}

#[cfg(test)]
mod tests;
