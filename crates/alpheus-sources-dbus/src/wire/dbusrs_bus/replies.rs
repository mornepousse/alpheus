//! Replies decoded into the readers' values: properties, objects, paths, saved settings.

use crate::wire::dbusrs_bus::errors::unexpected;

use crate::wire::objects::Objects;

use crate::wire::prop::Prop;

use crate::bluetooth::bluez;
use crate::nm::vpn;
use crate::nm::wifi;
use crate::wire::props::Props;
use alpheus_sources::network::saved::Saved;
use dbus::Message;
use dbus::arg::{ArgType, Iter};
use dbus::strings::{Path, Signature};
use std::collections::BTreeMap;
use std::io;

/// The most dictionaries kept from an `aa{sv}` (power-profiles-daemon offers three profiles).
pub const MAX_DICTS: usize = 16;

/// The most `vpn.data` entries walked in one profile: more is no plugin's.
const MAX_VPN_DATA: usize = 256;

/// The signature of the argument at `it`, `None` past the last one: dbus
/// 0.9.12's `Iter::signature` panics there (`Signature::new("").unwrap()` on
/// an empty string) — an empty or short body, which any local process may
/// send the bar as a unicast signal. Returns the `Signature` itself, not a
/// `String`: comparing it against a literal (`sig(it).as_deref() ==
/// Some("a{sv}")`) goes through its `Deref<Target = str>`, no copy beyond
/// the one `Iter::signature` already makes.
pub fn sig(it: &mut Iter<'_>) -> Option<Signature<'static>> {
    if it.arg_type() == ArgType::Invalid { None } else { Some(it.signature()) }
}

/// A `Path`'s string, with the one allocation `into_cstring` already makes
/// (`Path::to_string()` goes through `Display`, which copies again).
pub(super) fn path_string(p: Path<'_>) -> String {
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
pub(super) fn keys(it: &mut Iter<'_>) -> Vec<String> {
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
