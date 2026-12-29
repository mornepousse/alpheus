//! A message read: a call decoded into what the prompter is given, an owner that vanished, a failed check.

use std::collections::HashMap;

use dbus::Message;
use dbus::arg::{PropMap, RefArg};
use dbus::message::MessageType;

use super::calls::error_reply;
use super::{DBUS, INTROSPECTABLE, INTROSPECTION, INVALID_ARGS, PEER, PROMPTER_IFACE, PROMPTER_PATH, UNKNOWN_METHOD, UNKNOWN_OBJECT};
use crate::prompt::caller::Caller;
use crate::prompt::input::In;
use crate::prompt::kind::Kind;
use crate::prompt::variant::Variant;

/// What one incoming message is to the prompter.
pub(super) enum Decoded {
    /// A prompter call, answered by the `write` of its step.
    In(In),
    /// A call the bus layer answers itself: introspection, peer, unknown or malformed.
    Reply(Message),
    Ignore,
}

/// The name whose owner the bus daemon says is gone. The sender is checked: a peer can unicast a
/// forged signal.
pub(super) fn vanished(m: &Message) -> Option<String> {
    let from_bus = m.msg_type() == MessageType::Signal
        && m.sender().is_some_and(|s| &*s == DBUS)
        && m.interface().is_some_and(|i| &*i == DBUS)
        && m.member().is_some_and(|n| &*n == "NameOwnerChanged");
    if !from_bus {
        return None;
    }
    let (name, _, new) = m.read3::<&str, &str, &str>().ok()?;
    new.is_empty().then(|| name.to_owned())
}

/// The caller whose owner check `m` fails, the check settled. Only the bus daemon answers a check:
/// a peer can send a reply of its own with the right serial, which leaves the check pending.
pub(super) fn failed_check(checks: &mut HashMap<u32, String>, m: &Message) -> Option<String> {
    let serial = m.get_reply_serial()?;
    if !m.sender().is_some_and(|s| &*s == DBUS) || !checks.contains_key(&serial) {
        return None;
    }
    let name = checks.remove(&serial);
    name.filter(|_| m.msg_type() == MessageType::Error)
}

pub(super) fn decode(m: &Message) -> Decoded {
    if m.msg_type() != MessageType::MethodCall {
        return Decoded::Ignore;
    }
    let iface = m.interface();
    let member = m.member();
    let (iface, member) = (iface.as_deref(), member.as_deref().unwrap_or(""));
    let at_prompter = m.path().is_some_and(|p| &*p == PROMPTER_PATH);
    if iface == Some(INTROSPECTABLE) && member == "Introspect" {
        if !at_prompter {
            return Decoded::Reply(error_reply(m, UNKNOWN_OBJECT, c"Unknown object"));
        }
        return Decoded::Reply(m.method_return().append1(INTROSPECTION));
    }
    if iface == Some(PEER) {
        return dbus::channel::default_reply(m).map_or(Decoded::Ignore, Decoded::Reply);
    }
    let ours = matches!(member, "BeginPrompting" | "PerformPrompt" | "StopPrompting") && iface.is_none_or(|i| i == PROMPTER_IFACE);
    let Some(sender) = m.sender().filter(|_| ours && at_prompter) else {
        return Decoded::Reply(error_reply(m, UNKNOWN_METHOD, c"Unknown method"));
    };
    let caller = |path: &dbus::Path| Caller { name: sender.to_string(), path: path.to_string() };
    let invalid = || Decoded::Reply(error_reply(m, INVALID_ARGS, c"Invalid arguments"));
    match member {
        "BeginPrompting" => m.read1::<dbus::Path>().map_or_else(|_| invalid(), |p| Decoded::In(In::Begin(caller(&p)))),
        "StopPrompting" => m.read1::<dbus::Path>().map_or_else(|_| invalid(), |p| Decoded::In(In::Stop(caller(&p)))),
        _ => {
            let Ok((path, kind, props, exchange)) = m.read4::<dbus::Path, &str, PropMap, &str>() else {
                return invalid();
            };
            // gcr-system-prompter.c l. 936-942: "Invalid type argument".
            let kind = match kind {
                "password" => Kind::Password,
                "confirm" => Kind::Confirm,
                _ => return invalid(),
            };
            let changed = props.iter().filter_map(|(k, v)| Some((k.clone(), variant(&*v.0)?))).collect();
            Decoded::In(In::Perform { caller: caller(&path), kind, changed, exchange: exchange.to_owned() })
        }
    }
}

/// A D-Bus value as a prompt property; the types no property takes are `None`.
fn variant(v: &(dyn RefArg + 'static)) -> Option<Variant> {
    let any = v.as_any();
    if let Some(s) = v.as_str() {
        return Some(Variant::Str(s.to_owned()));
    }
    any.downcast_ref::<bool>().map(|b| Variant::Bool(*b)).or_else(|| any.downcast_ref::<i32>().map(|i| Variant::Int(*i)))
}
