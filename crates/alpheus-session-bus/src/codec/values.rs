//! The values of a body, read in place and bounded: a variant, a list of strings, a dict of properties.

use crate::wire::call::call_error::CallError;
use crate::wire::names::MPRIS_PLAYER_INTERFACE;
use alpheus_base::text::MAX_TEXT;
/// Moved to `text` (shared with the sound model); kept here for the codec and its callers.
use alpheus_base::text::clean;
use alpheus_sources::session::value::Value;
use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
use dbus::arg::{ArgType, Iter};
use dbus::strings::Path;

/// Most entries read from one `a{sv}` (a player's properties, its metadata): the rest is never decoded.
pub const MAX_ENTRIES: usize = 64;

/// Most strings read from one `as` (artists, invalidated names).
pub const MAX_LIST: usize = 32;

pub(in crate::codec) fn bad(what: impl Into<String>) -> CallError {
    CallError::BadReply(what.into())
}

/// The current argument, of type `T`, then the next one.
pub(in crate::codec) fn read<'a, T: dbus::arg::Get<'a> + dbus::arg::Arg>(it: &mut Iter<'a>, what: &str) -> Result<T, CallError> {
    it.read::<T>().map_err(|e| bad(format!("{what}: {e}")))
}

/// The u32 inside the variant at `it`; None when it holds anything else.
pub(in crate::codec) fn variant_u32(it: &mut Iter<'_>) -> Option<u32> {
    it.recurse(ArgType::Variant)?.get::<u32>()
}

/// The value inside the variant at `it` (a `Get` reply); None when `it` holds no variant.
pub(in crate::codec) fn variant(it: &mut Iter<'_>) -> Option<Value> {
    let mut v = it.recurse(ArgType::Variant)?;
    Some(value(&mut v, true))
}

/// One property value at `it`, inside its variant: `s` and `o` as
/// cleaned strings, every integer type as `Int` (a `t` beyond i64::MAX is `Other`), `d` as `Float`,
/// `b`, `as` (at most MAX_LIST, cleaned), and `a{sv}` as a `Map` only where `maps` allows it (the
/// `Metadata` property, one level down, nothing else); anything else `Other`, never an error.
pub(in crate::codec) fn value(it: &mut Iter<'_>, maps: bool) -> Value {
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
pub(in crate::codec) fn strings(it: &mut Iter<'_>) -> Option<Vec<String>> {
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
pub(in crate::codec) fn props(it: &mut Iter<'_>, maps: bool) -> Option<Vec<(String, Value)>> {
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
#[expect(clippy::type_complexity, reason = "a decoder's one-off pair of lists, named nowhere else")]
pub(in crate::codec) fn player_props(it: &mut Iter<'_>) -> Option<(Vec<(String, Value)>, Vec<String>)> {
    if it.get::<&str>()? != MPRIS_PLAYER_INTERFACE {
        return None;
    }
    it.next();
    let changed = props(it, true)?;
    it.next();
    let invalidated = if sig(it).as_deref() == Some("as") { strings(it)? } else { Vec::new() };
    Some((changed, invalidated))
}

/// An integer hint of the types clients use: `y`, `u`, `i`, `x`.
pub(in crate::codec) fn integer(v: &mut Iter<'_>) -> Option<i64> {
    match sig(v).as_deref() {
        Some("y") => v.get::<u8>().map(i64::from),
        Some("u") => v.get::<u32>().map(i64::from),
        Some("i") => v.get::<i32>().map(i64::from),
        Some("x") => v.get::<i64>(),
        _ => None,
    }
}
