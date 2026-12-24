//! gcr's prompter on the session bus: the names, the object, the method calls decoded to `In` and
//! the `Out`s written back as replies and callback calls. Non-blocking past `connect`: the program
//! polls `fd`, then `read` drains what libdbus holds, as the polkit resident does.
//!
//! The behaviour is gcr's `gcr/gcr-system-prompter.c` (GNOME GitLab, at 2709cd4c):
//! - `BeginPrompting`, `PerformPrompt` and `StopPrompting` are answered at once, the error the
//!   prompter chose or an empty return, before any callback call the same step makes;
//! - `PromptReady` and `PromptDone` are calls with `NO_AUTO_START` (l. 541, 560, 653), never waited
//!   on: their replies are read and dropped;
//! - each caller's unique name is watched from its first `BeginPrompting` (`g_bus_watch_name`,
//!   l. 781): a match on its `NameOwnerChanged`, then a `GetNameOwner` that catches a caller gone
//!   before the match was in place; either one is `In::Vanished`, once.
//!
//! Where it differs: gcr ends a prompt whose `PromptReady` gets an error back
//! (`on_prompt_ready_complete`, l. 598-609) and refuses a `PerformPrompt` until that reply came;
//! here the reply is not waited on, and a caller ends by `StopPrompting` or by leaving the bus.
//!
//! Contract with the program: every `In` that `read` returns is stepped and its outputs written,
//! in order, one `write` each, before anything else is written: the first method call still
//! unanswered is the one the `write` answers. After any `write`, `read` again until it returns
//! nothing: a flush can pull messages into libdbus's queue that the fd will not announce.
//!
//! Never:
//! - wait on a caller: a client that never answers its callback must not stall the prompter;
//! - start a client (`NO_AUTO_START` on every call), nor queue behind another prompter;
//! - log or `Debug` a bus name, a path or anything a caller sends.
//!
//! See: docs/features/keyring-prompt.md.

use std::collections::{HashMap, HashSet, VecDeque};
use std::os::fd::RawFd;
use std::time::Duration;

use dbus::Message;
use dbus::arg::{PropMap, RefArg, Variant as DVariant};
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::strings::ErrorName;

use crate::prompter::{Caller, In, Kind, Out};
use crate::props::Variant;

pub const SYSTEM_PROMPTER: &str = "org.gnome.keyring.SystemPrompter";
/// gcr's per-client name; served by the same object and the same queue (one card on screen: docs/features/keyring-prompt.md).
pub const PRIVATE_PROMPTER: &str = "org.gnome.keyring.PrivatePrompter";
pub const PROMPTER_PATH: &str = "/org/gnome/keyring/Prompter";
pub const PROMPTER_IFACE: &str = "org.gnome.keyring.internal.Prompter";
pub const CALLBACK_IFACE: &str = "org.gnome.keyring.internal.Prompter.Callback";

const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";
const PEER: &str = "org.freedesktop.DBus.Peer";
const INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";
const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
const UNKNOWN_OBJECT: &str = "org.freedesktop.DBus.Error.UnknownObject";
/// `RequestName` flags: never wait in the name's queue, take it from an owner that allows it.
const DO_NOT_QUEUE_REPLACE_EXISTING: u32 = 0x4 | 0x2;
const PRIMARY_OWNER: u32 = 1;
const ALREADY_OWNER: u32 = 4;
/// The blocking calls of `connect`, before the loop runs.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

const INTROSPECTION: &str = concat!(
    "<node><interface name=\"org.gnome.keyring.internal.Prompter\">",
    "<method name=\"BeginPrompting\"><arg type=\"o\" name=\"callback\" direction=\"in\"/></method>",
    "<method name=\"PerformPrompt\">",
    "<arg type=\"o\" name=\"callback\" direction=\"in\"/>",
    "<arg type=\"s\" name=\"type\" direction=\"in\"/>",
    "<arg type=\"a{sv}\" name=\"properties\" direction=\"in\"/>",
    "<arg type=\"s\" name=\"exchange\" direction=\"in\"/>",
    "</method>",
    "<method name=\"StopPrompting\"><arg type=\"o\" name=\"callback\" direction=\"in\"/></method>",
    "</interface>",
    "<interface name=\"org.freedesktop.DBus.Introspectable\">",
    "<method name=\"Introspect\"><arg type=\"s\" name=\"xml\" direction=\"out\"/></method>",
    "</interface>",
    "<interface name=\"org.freedesktop.DBus.Peer\">",
    "<method name=\"Ping\"/>",
    "<method name=\"GetMachineId\"><arg type=\"s\" name=\"machine_uuid\" direction=\"out\"/></method>",
    "</interface></node>"
);

/// What one incoming message is to the prompter.
enum Decoded {
    /// A prompter call, answered by the `write` of its step.
    In(In),
    /// A call the bus layer answers itself: introspection, peer, unknown or malformed.
    Reply(Message),
    Ignore,
}

/// Why `connect` failed: the program logs one fixed word for each and exits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectError {
    /// No bus to connect to, or it failed to answer.
    NoBus,
    /// A name is held by an owner that refuses replacement: another prompter runs.
    NameTaken,
}

pub struct Bus {
    channel: Channel,
    /// One entry per `In` handed out by `read`, oldest first: the call to answer, or none.
    pending: VecDeque<Option<Message>>,
    /// The unique names whose owner is watched: the callers seen since they first began.
    watched: HashSet<String>,
    /// `GetNameOwner` checks in flight: their serial and the name asked about.
    checks: HashMap<u32, String>,
}

impl Bus {
    /// Connects (`None`: the session bus) and takes both names, `DO_NOT_QUEUE | REPLACE_EXISTING`;
    /// `Err` when there is no bus or either name is held by an owner that refuses replacement.
    pub fn connect(address: Option<&str>) -> Result<Bus, ConnectError> {
        let no_bus = |_| ConnectError::NoBus;
        let mut channel = match address {
            None => Channel::get_private(BusType::Session).map_err(no_bus)?,
            Some(address) => {
                let mut channel = Channel::open_private(address).map_err(no_bus)?;
                channel.register().map_err(no_bus)?;
                channel
            }
        };
        for name in [SYSTEM_PROMPTER, PRIVATE_PROMPTER] {
            let m = bus_call("RequestName").append2(name, DO_NOT_QUEUE_REPLACE_EXISTING);
            let reply: u32 =
                channel.send_with_reply_and_block(m, CONNECT_TIMEOUT).map_err(no_bus)?.read1().map_err(|_| ConnectError::NoBus)?;
            if reply != PRIMARY_OWNER && reply != ALREADY_OWNER {
                return Err(ConnectError::NameTaken);
            }
        }
        channel.set_watch_enabled(true);
        Ok(Bus { channel, pending: VecDeque::new(), watched: HashSet::new(), checks: HashMap::new() })
    }

    /// The connection's fd, for the program's poll; `read` after it wakes.
    pub fn fd(&self) -> RawFd {
        self.channel.watch().fd
    }

    /// Whether the bus is still there; once it is gone, nothing can be served.
    pub fn connected(&self) -> bool {
        self.channel.is_connected()
    }

    /// Reads without blocking and drains what libdbus holds: the prompter's events, in order.
    /// Introspection, peer and malformed calls are answered here.
    pub fn read(&mut self) -> Vec<In> {
        let _ = self.channel.read_write(Some(Duration::ZERO));
        let mut ins = Vec::new();
        while let Some(m) = self.channel.pop_message() {
            match m.msg_type() {
                MessageType::MethodCall => match decode(&m) {
                    Decoded::In(input) => {
                        if let In::Begin(caller) = &input {
                            self.watch(&caller.name);
                        }
                        ins.push(input);
                        self.pending.push_back(Some(m));
                    }
                    Decoded::Reply(reply) => {
                        let _ = self.channel.send(reply);
                    }
                    Decoded::Ignore => {}
                },
                MessageType::Signal => {
                    if let Some(name) = vanished(&m) {
                        self.gone(name, &mut ins);
                    }
                }
                // A callback's reply is dropped; an owner check that failed means the caller left.
                MessageType::MethodReturn | MessageType::Error => {
                    if let Some(name) = failed_check(&mut self.checks, &m) {
                        self.gone(name, &mut ins);
                    }
                }
            }
        }
        self.channel.flush();
        ins
    }

    /// The outputs of one step: the answer of the call that step was for, then the callback calls.
    pub fn write(&mut self, out: &[Out]) {
        if let Some(Some(call)) = self.pending.pop_front() {
            let error = out.iter().find_map(|o| match o {
                Out::Error { name, .. } => Some(*name),
                _ => None,
            });
            let reply = match error {
                Some(name) => error_reply(&call, name, c"Prompting refused"),
                None => call.method_return(),
            };
            let _ = self.channel.send(reply);
        }
        for o in out {
            let call = match o {
                Out::Ready { to, reply, props, exchange } => ready_call(to, reply, props, exchange),
                Out::Done(to) => done_call(to),
                _ => None,
            };
            if let Some(call) = call {
                let _ = self.channel.send(call);
            }
        }
        self.channel.flush();
    }

    /// Starts watching `name`'s owner, once: the match, then the check of an owner already gone.
    fn watch(&mut self, name: &str) {
        if !self.watched.insert(name.to_owned()) {
            return;
        }
        let mut add = bus_call("AddMatch").append1(owner_rule(name));
        add.set_no_reply(true);
        let _ = self.channel.send(add);
        if let Ok(serial) = self.channel.send(bus_call("GetNameOwner").append1(name)) {
            self.checks.insert(serial, name.to_owned());
        }
    }

    /// `name` left the bus: one `Vanished`, and its watch removed.
    fn gone(&mut self, name: String, ins: &mut Vec<In>) {
        if !self.watched.remove(&name) {
            return;
        }
        let mut remove = bus_call("RemoveMatch").append1(owner_rule(&name));
        remove.set_no_reply(true);
        let _ = self.channel.send(remove);
        ins.push(In::Vanished(name));
        self.pending.push_back(None);
    }
}

fn bus_call(member: &str) -> Message {
    Message::new_method_call(DBUS, DBUS_PATH, DBUS, member).expect("fixed names are valid")
}

/// The match on one unique name leaving: nothing wakes the prompter for anyone else's names.
fn owner_rule(name: &str) -> String {
    format!("type='signal',sender='{DBUS}',interface='{DBUS}',member='NameOwnerChanged',arg0='{name}'")
}

/// The name whose owner the bus daemon says is gone. The sender is checked: a peer can unicast a
/// forged signal.
fn vanished(m: &Message) -> Option<String> {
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
fn failed_check(checks: &mut HashMap<u32, String>, m: &Message) -> Option<String> {
    let serial = m.get_reply_serial()?;
    if !m.sender().is_some_and(|s| &*s == DBUS) || !checks.contains_key(&serial) {
        return None;
    }
    let name = checks.remove(&serial);
    name.filter(|_| m.msg_type() == MessageType::Error)
}

fn error_reply(call: &Message, name: &str, text: &std::ffi::CStr) -> Message {
    let name = ErrorName::new(name).expect("fixed error names are valid");
    call.error(&name, text)
}

fn decode(m: &Message) -> Decoded {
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

fn callback_call(to: &Caller, member: &str) -> Option<Message> {
    let mut m = Message::new_method_call(to.name.as_str(), to.path.as_str(), CALLBACK_IFACE, member).ok()?;
    m.set_auto_start(false);
    Some(m)
}

/// `PromptReady(reply, properties, exchange)` on the caller's callback.
fn ready_call(to: &Caller, reply: &str, props: &[(String, Variant)], exchange: &str) -> Option<Message> {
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
fn done_call(to: &Caller) -> Option<Message> {
    callback_call(to, "PromptDone")
}

#[cfg(test)]
mod tests;
