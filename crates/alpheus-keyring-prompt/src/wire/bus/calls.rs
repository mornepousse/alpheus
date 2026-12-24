//! The messages the bus sends: the calls to the bus daemon and to a caller's callback, and an error reply.

use dbus::Message;
use dbus::arg::{PropMap, RefArg, Variant as DVariant};
use dbus::strings::ErrorName;

use super::{CALLBACK_IFACE, DBUS, DBUS_PATH};
use crate::prompt::caller::Caller;
use crate::prompt::variant::Variant;

pub(super) fn bus_call(member: &str) -> Message {
    Message::new_method_call(DBUS, DBUS_PATH, DBUS, member).expect("fixed names are valid")
}

/// The match on one unique name leaving: nothing wakes the prompter for anyone else's names.
pub(super) fn owner_rule(name: &str) -> String {
    format!("type='signal',sender='{DBUS}',interface='{DBUS}',member='NameOwnerChanged',arg0='{name}'")
}

pub(super) fn error_reply(call: &Message, name: &str, text: &std::ffi::CStr) -> Message {
    let name = ErrorName::new(name).expect("fixed error names are valid");
    call.error(&name, text)
}

fn callback_call(to: &Caller, member: &str) -> Option<Message> {
    let mut m = Message::new_method_call(to.name.as_str(), to.path.as_str(), CALLBACK_IFACE, member).ok()?;
    m.set_auto_start(false);
    Some(m)
}

/// `PromptReady(reply, properties, exchange)` on the caller's callback.
pub(super) fn ready_call(to: &Caller, reply: &str, props: &[(String, Variant)], exchange: &str) -> Option<Message> {
    let map: PropMap = props
        .iter()
        .map(|(k, v)| {
            let value: Box<dyn RefArg> = match v {
                Variant::Str(s) => Box::new(s.clone()),
                Variant::Bool(b) => Box::new(*b),
                Variant::Int(i) => Box::new(*i),
            };
            (k.clone(), DVariant(value))
        })
        .collect();
    Some(callback_call(to, "PromptReady")?.append3(reply, map, exchange))
}

/// `PromptDone()` on the caller's callback.
pub(super) fn done_call(to: &Caller) -> Option<Message> {
    callback_call(to, "PromptDone")
}
