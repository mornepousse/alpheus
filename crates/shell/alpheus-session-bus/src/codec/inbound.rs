//! `Inbound`, a call a client makes to the notification server, decoded and bounded.

use crate::codec::values::{MAX_ENTRIES, integer};
use crate::wire::names::{NOTIFICATIONS_INTERFACE, NOTIFICATIONS_PATH};
use alpheus_sources::session::clamp;
use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
use alpheus_vocab::notify::action::Action;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use dbus::Message;
use dbus::arg::{ArgType, Iter};
use dbus::message::MessageType;

/// Most (key, label) pairs read from Notify's `actions`: 200 actions cost 32 reads.
pub const MAX_ACTION_PAIRS: usize = 32;

/// A method call to the notification server, decoded raw: never
/// through a typed `read` of the whole body, which would decode `image-data` into dynamic values.
#[derive(Debug, Clone, PartialEq)]
pub enum Inbound {
    Notify(Incoming),
    Close(u32),
    Capabilities,
    ServerInfo,
    /// Not a call to the server, another member, or arguments of other types: refused.
    Unknown,
}

/// The hints alpheus reads.
struct Hints {
    urgency: Urgency,
    category: Option<String>,
    desktop_entry: Option<String>,
    transient: bool,
    resident: bool,
    tag: Option<String>,
    value: Option<u8>,
}

/// `m` decoded, when it is a method call on NOTIFICATIONS_PATH for NOTIFICATIONS_INTERFACE:
/// `Notify` exactly `susssasa{sv}` and an optional `i`, `CloseNotification(u)`, `GetCapabilities()`,
/// `GetServerInformation()`; anything else `Unknown`. A call with no interface header (D-Bus allows
/// one) is refused too, on purpose: libnotify, GDBus and Chromium always send the interface, and a
/// bare member could otherwise reach the server from any interface's namesake.
pub fn inbound(m: &Message) -> Inbound {
    let ours = m.msg_type() == MessageType::MethodCall
        && m.path().is_some_and(|p| &*p == NOTIFICATIONS_PATH)
        && m.interface().is_some_and(|i| &*i == NOTIFICATIONS_INTERFACE);
    if !ours {
        return Inbound::Unknown;
    }
    let mut it = m.iter_init();
    let empty = it.arg_type() == ArgType::Invalid;
    match m.member().as_deref() {
        Some("Notify") => notify_call(&mut it).map_or(Inbound::Unknown, Inbound::Notify),
        Some("CloseNotification") => match it.read::<u32>() {
            Ok(id) if it.arg_type() == ArgType::Invalid => Inbound::Close(id),
            _ => Inbound::Unknown,
        },
        Some("GetCapabilities") if empty => Inbound::Capabilities,
        Some("GetServerInformation") if empty => Inbound::ServerInfo,
        _ => Inbound::Unknown,
    }
}

/// Notify's arguments at `it`, one by one, each cleaned and capped by `notify`; the icon is checked
/// for its type and dropped; a missing `expire_timeout` is -1. None for a missing argument, one of
/// another type, or one too many.
fn notify_call(it: &mut Iter<'_>) -> Option<Incoming> {
    let app = it.read::<&str>().ok()?;
    let replaces_id = it.read::<u32>().ok()?;
    it.read::<&str>().ok()?;
    let summary = it.read::<&str>().ok()?;
    let body = it.read::<&str>().ok()?;
    if sig(it).as_deref() != Some("as") {
        return None;
    }
    let actions = actions(it)?;
    it.next();
    if sig(it).as_deref() != Some("a{sv}") {
        return None;
    }
    let h = hints(it)?;
    it.next();
    let expire_ms = match sig(it).as_deref() {
        None => -1,
        Some("i") => it.read::<i32>().ok()?,
        Some(_) => return None,
    };
    if sig(it).is_some() {
        return None;
    }
    Some(Incoming {
        app_name: clamp::app_text(app),
        replaces_id,
        summary: clamp::summary_text(summary),
        body: clamp::body_text(body),
        actions,
        urgency: h.urgency,
        expire_ms,
        desktop_entry: h.desktop_entry,
        category: h.category,
        transient: h.transient,
        resident: h.resident,
        tag: h.tag,
        value: h.value,
    })
}

/// Notify's `as` at `it`, read as (key, label) pairs: at most MAX_ACTION_PAIRS pairs read, each
/// through `clamp::action` (a refused key or one already kept: skipped), at most MAX_ACTIONS kept;
/// a last key without its label dropped.
fn actions(it: &mut Iter<'_>) -> Option<Vec<Action>> {
    let mut a = it.recurse(ArgType::Array)?;
    let mut out: Vec<Action> = Vec::new();
    for _ in 0..MAX_ACTION_PAIRS {
        let Some(key) = a.get::<&str>() else { break };
        if !a.next() {
            break;
        }
        let Some(label) = a.get::<&str>() else { break };
        if let Some(action) = clamp::action(key, label)
            && !out.iter().any(|x| x.key == action.key)
        {
            out.push(action);
        }
        if out.len() == clamp::MAX_ACTIONS || !a.next() {
            break;
        }
    }
    Some(out)
}

/// Notify's `a{sv}` at `it`: at most MAX_ENTRIES entries; only the seven hints read here are entered.
/// Every other one (`image-data`, `image_data`, `icon_data`, `image-path`, sound, `sender-pid`,
/// `x`, `y`…) is stepped over, its variant never recursed into: an image is never read.
fn hints(it: &mut Iter<'_>) -> Option<Hints> {
    let mut h =
        Hints { urgency: Urgency::Normal, category: None, desktop_entry: None, transient: false, resident: false, tag: None, value: None };
    let mut entries = it.recurse(ArgType::Array)?;
    for _ in 0..MAX_ENTRIES {
        let Some(mut entry) = entries.recurse(ArgType::DictEntry) else { break };
        let key = entry.read::<&str>().ok()?;
        let read = matches!(
            key,
            "urgency" | "transient" | "resident" | "category" | "desktop-entry" | "x-canonical-private-synchronous" | "value"
        );
        if read && let Some(mut v) = entry.recurse(ArgType::Variant) {
            match key {
                "urgency" => h.urgency = integer(&mut v).map_or(h.urgency, Urgency::from_level),
                "transient" => h.transient = flag(&mut v).unwrap_or(h.transient),
                "resident" => h.resident = flag(&mut v).unwrap_or(h.resident),
                "category" => h.category = v.get::<&str>().and_then(clamp::hint_text),
                "desktop-entry" => h.desktop_entry = v.get::<&str>().and_then(clamp::hint_text),
                "x-canonical-private-synchronous" => h.tag = v.get::<&str>().and_then(clamp::hint_text),
                "value" => h.value = integer(&mut v).map(|n| n.clamp(0, 100) as u8).or(h.value),
                _ => {}
            }
        }
        entries.next();
    }
    Some(h)
}

/// A flag hint: `b`, or an integer (≠ 0 is true).
fn flag(v: &mut Iter<'_>) -> Option<bool> {
    match sig(v).as_deref() {
        Some("b") => v.get::<bool>(),
        _ => integer(v).map(|n| n != 0),
    }
}
