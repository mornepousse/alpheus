//! `Reply`, the answer to a call, read by the call it answers.

use crate::tray::prop::Prop;
use crate::tray::prop_value::PropValue;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::property::Property;
use crate::wire::names::MAX_ITEMS;

use crate::codec::menu::layout::{Layout, layout};
use crate::codec::signal::color_scheme;
use crate::codec::values::{bad, props, read, variant, variant_u32};
/// Moved to `text` (shared with the sound model); kept here for the codec and its callers.
use alpheus_base::text::clean;
use alpheus_sources::session::tray::status::Status;
use alpheus_sources::session::value::Value;
use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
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
        | Call::PlayerSeek { .. }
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

/// A D-Bus error message → CallError::Remote(its name).
pub fn error(m: &Message) -> CallError {
    let mut copy = m.duplicate().ok();
    let name = copy.as_mut().and_then(|c| c.as_result().err()).and_then(|e| e.name().map(String::from));
    CallError::Remote(name.unwrap_or_default())
}

/// `as` at `it`, at most MAX_NAMES, never more allocated.
pub(in crate::codec) fn names(it: &mut Iter<'_>) -> Result<Vec<String>, CallError> {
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
