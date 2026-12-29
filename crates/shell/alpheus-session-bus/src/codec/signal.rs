//! Signals the tray reads, reduced to `Signal`, each checked for its sender and its shape.
//!
//! They come from the watcher, the item, the menu, the bus
//! driver and the settings portal.

use crate::codec::menu::menu_props::{MENU_PROPERTY_NAMES, MenuProps, menu_props};
use crate::codec::reply::MAX_SERVICE;
use crate::codec::values::player_props;
use crate::tray::prop::Prop;
use crate::tray::prop_set::PropSet;
use crate::wire::names::{
    APPEARANCE_NAMESPACE, COLOR_SCHEME_KEY, ITEM_INTERFACE, MAX_MENU_ENTRIES, MENU_INTERFACE, MPRIS_PATH, MPRIS_PLAYER_INTERFACE,
    PORTAL_PATH, PROPERTIES_INTERFACE, SETTINGS_INTERFACE, SYSTEMD_MANAGER, SYSTEMD_PATH, WATCHER_INTERFACE,
};
use alpheus_sources::session::tray::status::Status;
use alpheus_sources::session::value::Value;
use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
use alpheus_sources_dbus::wire::names::BUS_DRIVER;
use dbus::Message;
use dbus::arg::{ArgType, Iter};

/// A received signal, reduced to what the tray reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    /// Only from the bus driver (sender `org.freedesktop.DBus`): any peer may send a signal by that name.
    NameOwnerChanged {
        name: String,
        old: String,
        new: String,
    },
    /// NewTitle, NewIcon, NewAttentionIcon, NewToolTip (and NewStatus without an argument): the props to re-read.
    ItemChanged {
        sender: String,
        path: String,
        props: PropSet,
    },
    /// NewStatus(s): carries the value, nothing to re-read.
    ItemStatus {
        sender: String,
        path: String,
        status: Status,
    },
    /// Another watcher's signals (host-only mode): the service string as it sent it, uncut
    /// (`host::split_service` validates it); longer than MAX_SERVICE bytes → Other.
    ItemRegistered(String),
    ItemUnregistered(String),
    LayoutUpdated {
        sender: String,
        path: String,
        revision: u32,
        parent: i32,
    },
    ItemsPropertiesUpdated {
        sender: String,
        path: String,
        updated: Vec<(i32, MenuProps)>,
        removed: Vec<(i32, Vec<String>)>,
    },
    /// The portal's SettingChanged for (APPEARANCE_NAMESPACE, COLOR_SCHEME_KEY) on PORTAL_PATH; any other key → Other.
    ColorScheme(u32),
    /// A player's PropertiesChanged on MPRIS_PATH for the Player interface; the sender (its unique
    /// name) maps it to the player.
    PlayerProps {
        sender: String,
        changed: Vec<(String, Value)>,
        invalidated: Vec<String>,
    },
    /// A player's Seeked on MPRIS_PATH: its new position, in µs.
    Seeked {
        sender: String,
        us: i64,
    },
    /// The user manager's `PropertiesChanged` for its Manager interface on its object: the count is to be
    /// read again (the dict is never decoded: it may carry the Environment).
    UnitsChanged {
        sender: String,
    },
    /// The bus driver's NameAcquired, sent to us alone: that name is ours now (the consumer keeps
    /// the one it asked for: the watcher's comes on this connection too).
    NameAcquired(String),
    /// The bus driver's NameLost, sent to us alone: that name is no longer ours.
    NameLost(String),
    /// Anything else, or a body that does not parse.
    Other,
}

/// `m` decoded; `NameOwnerChanged` is believed from the bus driver only.
// the unicast guards stay explicit before the broadcast rows, though they answer as the fallback does.
#[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
pub fn signal(m: &Message) -> Signal {
    let text = |s: Option<String>| s.unwrap_or_default();
    let sender = text(m.sender().map(|s| s.to_string()));
    let path = text(m.path().map(|p| p.to_string()));
    let interface = text(m.interface().map(|i| i.to_string()));
    let member = text(m.member().map(|x| x.to_string()));
    let mut it = m.iter_init();
    let changed = |p: Prop| {
        let mut props = PropSet::default();
        props.insert(p);
        Signal::ItemChanged { sender: sender.clone(), path: path.clone(), props }
    };
    match (interface.as_str(), member.as_str()) {
        (BUS_DRIVER, "NameOwnerChanged") if sender != BUS_DRIVER => Signal::Other,
        (BUS_DRIVER, "NameOwnerChanged") => match m.read3::<&str, &str, &str>() {
            Ok((name, old, new)) => Signal::NameOwnerChanged { name: name.into(), old: old.into(), new: new.into() },
            Err(_) => Signal::Other,
        },
        // Unicast from the bus driver only: a peer's signal by these names, or a broadcast, is not it.
        (BUS_DRIVER, "NameAcquired" | "NameLost") if sender != BUS_DRIVER || m.destination().is_none() => Signal::Other,
        (BUS_DRIVER, "NameAcquired") => it.get::<&str>().map_or(Signal::Other, |n| Signal::NameAcquired(n.into())),
        (BUS_DRIVER, "NameLost") => it.get::<&str>().map_or(Signal::Other, |n| Signal::NameLost(n.into())),
        (ITEM_INTERFACE, "NewTitle") => changed(Prop::Title),
        (ITEM_INTERFACE, "NewIcon") => changed(Prop::IconName),
        (ITEM_INTERFACE, "NewAttentionIcon") => changed(Prop::AttentionIconName),
        (ITEM_INTERFACE, "NewToolTip") => changed(Prop::ToolTip),
        (ITEM_INTERFACE, "NewStatus") => match it.get::<&str>() {
            Some(s) => Signal::ItemStatus { sender, path, status: Status::parse(s) },
            None => changed(Prop::Status),
        },
        (WATCHER_INTERFACE, "StatusNotifierItemRegistered") => {
            service(&mut it).map_or(Signal::Other, |s| Signal::ItemRegistered(s.to_string()))
        }
        (WATCHER_INTERFACE, "StatusNotifierItemUnregistered") => {
            service(&mut it).map_or(Signal::Other, |s| Signal::ItemUnregistered(s.to_string()))
        }
        (MENU_INTERFACE, "LayoutUpdated") => match m.read2::<u32, i32>() {
            Ok((revision, parent)) => Signal::LayoutUpdated { sender, path, revision, parent },
            Err(_) => Signal::Other,
        },
        // A unicast signal (destination set) reaches us whatever the match rules say: any peer could
        // send one. Only a broadcast, through the sender-filtered rule, is the portal's.
        (SETTINGS_INTERFACE, "SettingChanged") if m.destination().is_some() => Signal::Other,
        (SETTINGS_INTERFACE, "SettingChanged") if path == PORTAL_PATH => {
            let namespace = it.get::<&str>();
            it.next();
            let key = it.get::<&str>();
            it.next();
            match (namespace, key) {
                (Some(APPEARANCE_NAMESPACE), Some(COLOR_SCHEME_KEY)) => color_scheme(&mut it).map_or(Signal::Other, Signal::ColorScheme),
                _ => Signal::Other,
            }
        }
        // Like the portal's: a unicast signal reaches us whatever the rules say; only broadcasts count.
        (PROPERTIES_INTERFACE, "PropertiesChanged") | (MPRIS_PLAYER_INTERFACE, "Seeked") if m.destination().is_some() => Signal::Other,
        (PROPERTIES_INTERFACE, "PropertiesChanged") if path == MPRIS_PATH => match player_props(&mut it) {
            Some((changed, invalidated)) => Signal::PlayerProps { sender, changed, invalidated },
            None => Signal::Other,
        },
        (PROPERTIES_INTERFACE, "PropertiesChanged") if path == SYSTEMD_PATH => match it.get::<&str>() {
            Some(SYSTEMD_MANAGER) => Signal::UnitsChanged { sender },
            _ => Signal::Other,
        },
        (MPRIS_PLAYER_INTERFACE, "Seeked") if path == MPRIS_PATH => match it.get::<i64>() {
            Some(us) => Signal::Seeked { sender, us },
            None => Signal::Other,
        },
        (MENU_INTERFACE, "ItemsPropertiesUpdated") => match properties_updated(&mut it) {
            Some((updated, removed)) => Signal::ItemsPropertiesUpdated { sender, path, updated, removed },
            None => Signal::Other,
        },
        _ => Signal::Other,
    }
}

/// `v(u)`, or `v(v(u))` as some portal backends wrap it: the u32; anything else None.
pub(super) fn color_scheme(it: &mut Iter<'_>) -> Option<u32> {
    let mut v = it.recurse(ArgType::Variant)?;
    if v.arg_type() == ArgType::Variant {
        v = v.recurse(ArgType::Variant)?;
    }
    v.get::<u32>()
}

/// A registration string, as sent (never cleaned: `host::split_service`
/// validates it as a bus name and an object path), at most MAX_SERVICE bytes.
fn service<'a>(it: &mut Iter<'a>) -> Option<&'a str> {
    it.get::<&str>().filter(|s| s.len() <= MAX_SERVICE)
}

/// `a(ia{sv})a(ias)`, each list at most MAX_MENU_ENTRIES long.
#[expect(clippy::type_complexity, reason = "a decoder's one-off pair of lists, named nowhere else")]
fn properties_updated(it: &mut Iter<'_>) -> Option<(Vec<(i32, MenuProps)>, Vec<(i32, Vec<String>)>)> {
    if sig(it).as_deref() != Some("a(ia{sv})") {
        return None;
    }
    let mut updated = Vec::new();
    let mut a = it.recurse(ArgType::Array)?;
    while updated.len() < MAX_MENU_ENTRIES
        && let Some(mut entry) = a.recurse(ArgType::Struct)
    {
        let id = entry.read::<i32>().ok()?;
        updated.push((id, menu_props(&mut entry)?));
        a.next();
    }
    it.next();
    if sig(it).as_deref() != Some("a(ias)") {
        return None;
    }
    let mut removed = Vec::new();
    let mut a = it.recurse(ArgType::Array)?;
    while removed.len() < MAX_MENU_ENTRIES
        && let Some(mut entry) = a.recurse(ArgType::Struct)
    {
        let id = entry.read::<i32>().ok()?;
        let mut names = Vec::new();
        let mut n = entry.recurse(ArgType::Array)?;
        while names.len() < MENU_PROPERTY_NAMES.len()
            && let Some(s) = n.get::<&str>()
        {
            if MENU_PROPERTY_NAMES.contains(&s) {
                names.push(s.to_string());
            }
            n.next();
        }
        removed.push((id, names));
        a.next();
    }
    Some((updated, removed))
}
