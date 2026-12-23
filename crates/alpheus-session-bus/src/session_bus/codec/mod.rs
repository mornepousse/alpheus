//! What the tray reads from the session bus, decoded in place with libdbus's
//! iterators (`dbus::arg::Iter`), bounded while decoding: applications are
//! untrusted peers. Replies are read by the call they answer (its kind
//! decides the expected body); a body of the wrong type is `BadReply`, never
//! a panic; icon pixmaps, menu icons and shortcuts are never decoded — the
//! tooltip's pixmap array is stepped over with `next()`.
//!
//! Never:
//! - trust a peer: every length is bounded while decoding, a body of the wrong type is an error
//!   rather than a panic (`the_notification_server_has_no_panicking_path` covers this file), and
//!   an image or sound hint is stepped over, never read (`tests/notify_inbound.rs` proves an 8 MiB
//!   `image-data` costs the decode less than 4 KiB);
//! - clean a text here: the cleaners are `notify/mod.rs`'s and `text.rs`'s, called from this file.
//!
//! See: docs/features/notifications.md ("What it keeps of a notification"), docs/features/tray.md,
//! docs/measurements.md.

use super::bus::{Call, CallError, Property};
use super::{
    APPEARANCE_NAMESPACE, COLOR_SCHEME_KEY, ITEM_INTERFACE, MAX_ITEMS, MAX_MENU_DEPTH, MAX_MENU_ENTRIES, MENU_INTERFACE, MPRIS_PATH,
    MPRIS_PLAYER_INTERFACE, NOTIFICATIONS_INTERFACE, NOTIFICATIONS_PATH, PORTAL_PATH, PROPERTIES_INTERFACE, Prop, PropSet, PropValue,
    SETTINGS_INTERFACE, SYSTEMD_MANAGER, SYSTEMD_PATH, WATCHER_INTERFACE,
};
use alpheus_base::text::MAX_TEXT;
/// Moved to `text` (shared with the sound model); kept here for the codec and its callers.
use alpheus_base::text::clean;
use alpheus_sources::session::tray::status::Status;
use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
use alpheus_sources_dbus::wire::names::BUS_DRIVER;
use alpheus_vocab::vocab::{Action, Incoming, Urgency};
use dbus::Message;
use dbus::arg::{ArgType, Iter};
use dbus::message::MessageType;
use dbus::strings::Path;

/// Most names read from one `ListNames` reply or another watcher's list (a
/// session has a few hundred; the rest is never allocated).
const MAX_NAMES: usize = 64 * MAX_ITEMS;

/// Longest registration string another watcher's signal may carry, in bytes
/// (a bus name is at most 255 bytes, plus an object path): passed uncut for
/// `host::split_service` to validate, refused beyond.
pub const MAX_SERVICE: usize = 1024;

/// Most entries read from one `a{sv}` (a player's properties, its metadata): the rest is never decoded.
pub const MAX_ENTRIES: usize = 64;
/// Most strings read from one `as` (artists, invalidated names).
pub const MAX_LIST: usize = 32;
/// Most (key, label) pairs read from Notify's `actions`: 200 actions cost 32 reads.
pub const MAX_ACTION_PAIRS: usize = 32;

/// A decoded answer, by the call it answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Activate, SecondaryActivate, ContextMenu, Scroll, AddMatch, RemoveMatch, RegisterStatusNotifierHost, Event.
    Unit,
    Prop(PropValue),
    /// ListNames, or another watcher's RegisteredStatusNotifierItems.
    Names(Vec<String>),
    Owner(String),
    Pid(u32),
    /// RequestName's reply code (1 primary owner, 3 exists, …).
    RequestName(u32),
    /// AboutToShow's needUpdate.
    NeedUpdate(bool),
    Layout(Layout),
    /// ReadOne's color-scheme (0 no preference, 1 dark, 2 light; any other value is kept, `portal_mode` maps it).
    ColorScheme(u32),
    /// A player's properties: GetAll's, or `[("Metadata", Map)]` from PlayerMetadata.
    Props(Vec<(String, Value)>),
    /// PlayerIdentity's name, cleaned.
    Text(String),
    /// PlayerPosition's µs (as sent: the model clamps it).
    Position(i64),
    /// The user manager's `NFailedUnits`.
    Count(u32),
}

fn bad(what: impl Into<String>) -> CallError {
    CallError::BadReply(what.into())
}

/// The current argument, of type `T`, then the next one.
fn read<'a, T: dbus::arg::Get<'a> + dbus::arg::Arg>(it: &mut Iter<'a>, what: &str) -> Result<T, CallError> {
    it.read::<T>().map_err(|e| bad(format!("{what}: {e}")))
}

/// Decodes `m`, the method return answering `call` (its kind decides the expected body).
/// An error message answers `Err(error(m))`.
pub fn reply(call: &Call, m: &Message) -> Result<Reply, CallError> {
    if m.msg_type() == MessageType::Error {
        return Err(error(m));
    }
    let mut it = m.iter_init();
    match call {
        Call::Activate { .. }
        | Call::SecondaryActivate { .. }
        | Call::ContextMenu { .. }
        | Call::Scroll { .. }
        | Call::AddMatch { .. }
        | Call::RemoveMatch { .. }
        | Call::RegisterStatusNotifierHost { .. }
        | Call::Event { .. }
        | Call::PlayerControl { .. }
        | Call::SubscribeUnits { .. } => Ok(Reply::Unit),
        Call::Get { property: Property::Item(p), .. } => item_property(*p, &mut it).map(Reply::Prop),
        Call::Get { property: Property::RegisteredItems, .. } => {
            let mut v = it.recurse(ArgType::Variant).ok_or_else(|| bad("RegisteredStatusNotifierItems: not a variant"))?;
            names(&mut v).map(Reply::Names)
        }
        Call::Get { property: Property::NFailedUnits, .. } => match variant_u32(&mut it) {
            Some(n) => Ok(Reply::Count(n)),
            None => Err(bad("NFailedUnits: not a u32 in a variant")),
        },
        Call::ListNames => names(&mut it).map(Reply::Names),
        Call::GetNameOwner { .. } => read::<&str>(&mut it, "GetNameOwner").map(|s| Reply::Owner(s.to_string())),
        Call::GetConnectionUnixProcessID { .. } => read::<u32>(&mut it, "GetConnectionUnixProcessID").map(Reply::Pid),
        Call::RequestName | Call::RequestNotifications => read::<u32>(&mut it, "RequestName").map(Reply::RequestName),
        Call::AboutToShow { .. } => read::<bool>(&mut it, "AboutToShow").map(Reply::NeedUpdate),
        Call::GetLayout { .. } => layout(&mut it).map(Reply::Layout),
        Call::ReadOne => color_scheme(&mut it).map(Reply::ColorScheme).ok_or_else(|| bad(format!("color-scheme is {:?}", sig(&mut it)))),
        Call::PlayerGetAll { .. } => props(&mut it, true).map(Reply::Props).ok_or_else(|| bad(format!("GetAll is {:?}", sig(&mut it)))),
        Call::PlayerMetadata { .. } => match variant(&mut it) {
            Some(map @ Value::Map(_)) => Ok(Reply::Props(vec![("Metadata".into(), map)])),
            _ => Err(bad("Metadata: not an a{sv} in a variant")),
        },
        Call::PlayerIdentity { .. } => match variant(&mut it) {
            Some(Value::Str(name)) => Ok(Reply::Text(name)),
            _ => Err(bad("Identity: not a string in a variant")),
        },
        Call::PlayerPosition { .. } => match variant(&mut it) {
            Some(Value::Int(us)) => Ok(Reply::Position(us)),
            _ => Err(bad("Position: not an integer in a variant")),
        },
    }
}

/// The u32 inside the variant at `it`; None when it holds anything else.
fn variant_u32(it: &mut Iter<'_>) -> Option<u32> {
    it.recurse(ArgType::Variant)?.get::<u32>()
}

/// The value inside the variant at `it` (a `Get` reply); None when `it` holds no variant.
fn variant(it: &mut Iter<'_>) -> Option<Value> {
    let mut v = it.recurse(ArgType::Variant)?;
    Some(value(&mut v, true))
}

/// One property value at `it`, inside its variant: `s` and `o` as
/// cleaned strings, every integer type as `Int` (a `t` beyond i64::MAX is `Other`), `d` as `Float`,
/// `b`, `as` (at most MAX_LIST, cleaned), and `a{sv}` as a `Map` only where `maps` allows it (the
/// `Metadata` property, one level down, nothing else); anything else `Other`, never an error.
fn value(it: &mut Iter<'_>, maps: bool) -> Value {
    let v = match sig(it).as_deref() {
        Some("s") => it.get::<&str>().map(|s| Value::Str(clean(s))),
        Some("o") => it.get::<Path>().map(|p| Value::Str(clean(&p))),
        Some("x") => it.get::<i64>().map(Value::Int),
        Some("i") => it.get::<i32>().map(|n| Value::Int(n.into())),
        Some("u") => it.get::<u32>().map(|n| Value::Int(n.into())),
        Some("t") => it.get::<u64>().and_then(|n| i64::try_from(n).ok()).map(Value::Int),
        Some("n") => it.get::<i16>().map(|n| Value::Int(n.into())),
        Some("q") => it.get::<u16>().map(|n| Value::Int(n.into())),
        Some("y") => it.get::<u8>().map(|n| Value::Int(n.into())),
        Some("d") => it.get::<f64>().map(Value::Float),
        Some("b") => it.get::<bool>().map(Value::Bool),
        Some("as") => strings(it).map(Value::StrList),
        Some("a{sv}") if maps => props(it, false).map(Value::Map),
        _ => None,
    };
    v.unwrap_or(Value::Other)
}

/// `as` at `it`: at most MAX_LIST strings, each cleaned.
fn strings(it: &mut Iter<'_>) -> Option<Vec<String>> {
    let mut a = it.recurse(ArgType::Array)?;
    let mut out = Vec::new();
    while out.len() < MAX_LIST
        && let Some(s) = a.get::<&str>()
    {
        out.push(clean(s));
        a.next();
    }
    Some(out)
}

/// `a{sv}` at `it`: at most MAX_ENTRIES entries read (a skipped one counts too), a key longer than
/// MAX_TEXT bytes skipped, each value decoded by `value` (`maps`: whether the `Metadata` value may
/// itself be an `a{sv}`; any other key's never is).
fn props(it: &mut Iter<'_>, maps: bool) -> Option<Vec<(String, Value)>> {
    if sig(it).as_deref() != Some("a{sv}") {
        return None;
    }
    let mut entries = it.recurse(ArgType::Array)?;
    let mut out = Vec::new();
    for _ in 0..MAX_ENTRIES {
        let Some(mut entry) = entries.recurse(ArgType::DictEntry) else { break };
        let key = entry.read::<&str>().ok()?;
        let mut v = entry.recurse(ArgType::Variant)?;
        if key.len() <= MAX_TEXT {
            out.push((key.to_string(), value(&mut v, maps && key == "Metadata")));
        }
        entries.next();
    }
    Some(out)
}

/// PropertiesChanged's `sa{sv}as` for the Player interface: its changed properties and the names it
/// invalidated (absent: none). Another interface → None.
#[allow(clippy::type_complexity)]
fn player_props(it: &mut Iter<'_>) -> Option<(Vec<(String, Value)>, Vec<String>)> {
    if it.get::<&str>()? != MPRIS_PLAYER_INTERFACE {
        return None;
    }
    it.next();
    let changed = props(it, true)?;
    it.next();
    let invalidated = if sig(it).as_deref() == Some("as") { strings(it)? } else { Vec::new() };
    Some((changed, invalidated))
}

/// A D-Bus error message → CallError::Remote(its name).
pub fn error(m: &Message) -> CallError {
    let mut copy = m.duplicate().ok();
    let name = copy.as_mut().and_then(|c| c.as_result().err()).and_then(|e| e.name().map(String::from));
    CallError::Remote(name.unwrap_or_default())
}

/// `as` at `it`, at most MAX_NAMES, never more allocated.
fn names(it: &mut Iter<'_>) -> Result<Vec<String>, CallError> {
    if sig(it).as_deref() != Some("as") {
        return Err(bad(format!("names: {:?}", sig(it))));
    }
    let mut out = Vec::new();
    let mut a = it.recurse(ArgType::Array).ok_or_else(|| bad("names: not an array"))?;
    while out.len() < MAX_NAMES
        && let Some(s) = a.get::<&str>()
    {
        if s.len() <= MAX_SERVICE {
            out.push(s.to_string());
        }
        a.next();
    }
    Ok(out)
}

/// One item property, inside its `Get` variant.
fn item_property(p: Prop, it: &mut Iter<'_>) -> Result<PropValue, CallError> {
    let mut v = it.recurse(ArgType::Variant).ok_or_else(|| bad(format!("{}: not a variant", p.name())))?;
    let found = sig(&mut v);
    let wrong = || bad(format!("{} is {found:?}", p.name()));
    match p {
        Prop::Id | Prop::Title | Prop::IconName | Prop::AttentionIconName => {
            v.get::<&str>().map(|s| PropValue::Text(clean(s))).ok_or_else(wrong)
        }
        Prop::Status => v.get::<&str>().map(|s| PropValue::Status(Status::parse(s))).ok_or_else(wrong),
        Prop::Menu => v.get::<Path>().filter(|o| o.len() <= MAX_SERVICE).map(|o| PropValue::Path(o.to_string())).ok_or_else(wrong),
        Prop::ItemIsMenu => v.get::<bool>().map(PropValue::Bool).ok_or_else(wrong),
        Prop::ToolTip => tooltip_title(&mut v).map(|t| PropValue::Text(clean(t))).ok_or_else(wrong),
    }
}

/// `(sa(iiay)ss)`: the third field, the title. The icon name is not read and
/// the pixmap array is stepped over whatever it holds — never decoded.
fn tooltip_title<'a>(v: &mut Iter<'a>) -> Option<&'a str> {
    let mut fields = v.recurse(ArgType::Struct)?;
    fields.get::<&str>()?;
    fields.next();
    fields.next();
    fields.get::<&str>()
}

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

/// The hints alpheus reads.
struct Hints {
    urgency: Urgency,
    category: Option<String>,
    desktop_entry: Option<String>,
    transient: bool,
    resident: bool,
    tag: Option<String>,
}

/// Notify's `a{sv}` at `it`: at most MAX_ENTRIES entries; only the six hints read here are entered.
/// Every other one (`image-data`, `image_data`, `icon_data`, `image-path`, sound, `sender-pid`,
/// `x`, `y`…) is stepped over, its variant never recursed into: an image is never read.
fn hints(it: &mut Iter<'_>) -> Option<Hints> {
    let mut h = Hints { urgency: Urgency::Normal, category: None, desktop_entry: None, transient: false, resident: false, tag: None };
    let mut entries = it.recurse(ArgType::Array)?;
    for _ in 0..MAX_ENTRIES {
        let Some(mut entry) = entries.recurse(ArgType::DictEntry) else { break };
        let key = entry.read::<&str>().ok()?;
        let read = matches!(key, "urgency" | "transient" | "resident" | "category" | "desktop-entry" | "x-canonical-private-synchronous");
        if read && let Some(mut v) = entry.recurse(ArgType::Variant) {
            match key {
                "urgency" => h.urgency = integer(&mut v).map_or(h.urgency, Urgency::from_level),
                "transient" => h.transient = flag(&mut v).unwrap_or(h.transient),
                "resident" => h.resident = flag(&mut v).unwrap_or(h.resident),
                "category" => h.category = v.get::<&str>().and_then(clamp::hint_text),
                "desktop-entry" => h.desktop_entry = v.get::<&str>().and_then(clamp::hint_text),
                "x-canonical-private-synchronous" => h.tag = v.get::<&str>().and_then(clamp::hint_text),
                _ => {}
            }
        }
        entries.next();
    }
    Some(h)
}

/// An integer hint of the types clients use: `y`, `u`, `i`, `x`.
fn integer(v: &mut Iter<'_>) -> Option<i64> {
    match sig(v).as_deref() {
        Some("y") => v.get::<u8>().map(i64::from),
        Some("u") => v.get::<u32>().map(i64::from),
        Some("i") => v.get::<i32>().map(i64::from),
        Some("x") => v.get::<i64>(),
        _ => None,
    }
}

/// A flag hint: `b`, or an integer (≠ 0 is true).
fn flag(v: &mut Iter<'_>) -> Option<bool> {
    match sig(v).as_deref() {
        Some("b") => v.get::<bool>(),
        _ => integer(v).map(|n| n != 0),
    }
}

/// A dbusmenu label: one leading-mnemonic `_` removed per occurrence, `__` → `_`, then `clean`.
pub fn label(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if chars.peek() == Some(&'_') {
            chars.next();
            out.push('_');
        }
        if out.len() > 4 * MAX_TEXT {
            break;
        }
    }
    clean(&out)
}

use alpheus_sources::session::clamp;
mod menu;
pub use menu::{Layout, MenuNode, MenuProps, Toggle};
use menu::{MENU_PROPERTY_NAMES, layout, menu_props};
mod signal;
use alpheus_sources::session::value::Value;
use signal::color_scheme;
pub use signal::{Signal, signal};

#[cfg(test)]
mod tests;
