//! The `org.kde.StatusNotifierWatcher` object, dispatched by hand on the incoming message.
//!
//! It is dispatched on the incoming `dbus::Message`
//! (as `router.rs` does for the other objects): what real clients check
//! before registering — Chromium reads
//! `IsStatusNotifierHostRegistered`, KDE reads `ProtocolVersion`,
//! libayatana falls back on an error reply — plus `Introspectable` and
//! `Peer` (every path; `GetMachineId` read from the files, `Ping` through `default_reply`). Registrations are answered at once and queued for the host;
//! nothing is served unless the daemon owns the watcher's name.
//!
//! Never:
//! - serve more than the properties and the two methods real clients read
//!   (`tray_d_bus_is_confined_and_allowlisted`);
//! - replace another watcher: the name is requested without queue-jumping, and a second host is
//!   left alone.
//!
//! See: docs/features/tray.md ("How it is built").

use crate::codec::reply::MAX_SERVICE;
use crate::tray::introspection::{INTROSPECTION, ROOT_INTROSPECTION};
use crate::tray::items::changes::Changes;
use crate::wire::messages::refusal;
use crate::wire::names::{WATCHER_INTERFACE, WATCHER_PATH};
use alpheus_sources_dbus::wire::names::PROPERTIES;
use dbus::Message;
use dbus::arg::{IterAppend, Variant};
use dbus::strings::{ErrorName, Signature};

const PEER: &str = "org.freedesktop.DBus.Peer";
const INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

/// `org.kde.StatusNotifierWatcher` at WATCHER_PATH: RegisterStatusNotifierItem(s) (answered at once,
/// idempotent), RegisterStatusNotifierHost(s) (accepted), properties RegisteredStatusNotifierItems (as),
/// IsStatusNotifierHostRegistered (b, true while serving), ProtocolVersion (i, 0), Set → PropertyReadOnly;
/// Introspectable on WATCHER_PATH and "/"; Peer.GetMachineId on any path (read here, never by libdbus); every other
/// call gets `dbus::channel::default_reply` (Peer.Ping on any path, UnknownMethod).
#[derive(Debug, Default)]
pub struct Watcher {
    serving: bool,
    /// RegisteredStatusNotifierItems, Plasma's `"<service><path>"`.
    entries: Vec<String>,
    /// Registrations not taken yet: (service string, sender's unique name).
    registrations: Vec<(String, String)>,
    /// Where `etc/machine-id` is looked for; none is `/`. Only a test sets it.
    root: Option<std::path::PathBuf>,
}

/// The answer to `call`, none when it asked for none.
fn answer(call: &Message, reply: Message) -> Vec<Message> {
    if call.get_no_reply() { Vec::new() } else { vec![reply] }
}

fn failure(call: &Message, name: &str, text: &str) -> Vec<Message> {
    let text = std::ffi::CString::new(text).unwrap_or_default();
    answer(call, call.error(&ErrorName::from(name), &text))
}

/// A wrong argument list is answered `Failed` with the mismatch's own text.
fn mismatch(call: &Message, error: dbus::arg::TypeMismatchError) -> Vec<Message> {
    failure(call, "org.freedesktop.DBus.Error.Failed", &error.to_string())
}

impl Watcher {
    pub fn new() -> Watcher {
        Watcher::default()
    }

    /// A watcher reading the machine-id under `root` instead of `/`.
    #[cfg(test)]
    pub(super) fn with_root(root: &std::path::Path) -> Watcher {
        Watcher { root: Some(root.to_path_buf()), ..Watcher::default() }
    }

    /// The machine-id: `/etc/machine-id`, then `/var/lib/dbus/machine-id`, 32 hex digits once trimmed.
    /// Read here, never through libdbus, which aborts the process when neither file exists.
    fn machine_id(&self) -> Option<String> {
        let root = self.root.as_deref().unwrap_or_else(|| std::path::Path::new("/"));
        ["etc/machine-id", "var/lib/dbus/machine-id"].iter().find_map(|file| {
            let id = std::fs::read_to_string(root.join(file)).ok()?;
            let id = id.trim();
            (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_owned())
        })
    }

    /// Serving only while the daemon owns WATCHER_NAME; otherwise every call is refused (UnknownMethod).
    pub fn set_serving(&mut self, serving: bool) {
        self.serving = serving;
    }

    #[cfg(test)]
    pub fn is_serving(&self) -> bool {
        self.serving
    }

    /// Handles one incoming method call; the messages to send back (replies, errors).
    pub fn handle(&mut self, call: Message) -> Vec<Message> {
        let path = call.path();
        let interface = call.interface();
        let member = call.member();
        let (path, interface, member) =
            (path.as_deref().unwrap_or(""), interface.as_deref().unwrap_or(""), member.as_deref().unwrap_or(""));
        let set = path == WATCHER_PATH && interface == PROPERTIES && member == "Set";
        if !self.serving || set {
            return if self.serving {
                failure(&call, "org.freedesktop.DBus.Error.PropertyReadOnly", "the watcher's properties are read-only")
            } else if call.get_no_reply() {
                Vec::new()
            } else {
                vec![refusal(&call)]
            };
        }
        match (path, interface, member) {
            ("/", INTROSPECTABLE, "Introspect") => answer(&call, call.method_return().append1(ROOT_INTROSPECTION)),
            (WATCHER_PATH, INTROSPECTABLE, "Introspect") => answer(&call, call.method_return().append1(INTROSPECTION)),
            (WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem") => match call.read1::<String>() {
                Ok(service) => {
                    // Longer than any service string the host would accept: dropped before it is kept.
                    if service.len() <= MAX_SERVICE {
                        let sender = call.sender().map(|s| s.to_string()).unwrap_or_default();
                        self.registrations.push((service, sender));
                    }
                    answer(&call, call.method_return())
                }
                Err(e) => mismatch(&call, e),
            },
            // Plasma ignores the argument too: we are the only host that matters here.
            (WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierHost") => match call.read1::<String>() {
                Ok(_) => answer(&call, call.method_return()),
                Err(e) => mismatch(&call, e),
            },
            (WATCHER_PATH, PROPERTIES, "Get") => match call.read2::<String, String>() {
                Ok((iface, _)) if iface != WATCHER_INTERFACE => unknown_interface(&call, &iface),
                Ok((_, name)) => {
                    let mut reply = call.method_return();
                    if self.append_property(&mut IterAppend::new(&mut reply), &name) {
                        answer(&call, reply)
                    } else {
                        failure(&call, "org.freedesktop.DBus.Error.UnknownProperty", &format!("Unknown property {name}"))
                    }
                }
                Err(e) => mismatch(&call, e),
            },
            (WATCHER_PATH, PROPERTIES, "GetAll") => match call.read1::<String>() {
                // An empty name asks for every interface's properties: only the watcher has any.
                Ok(iface) if !iface.is_empty() && iface != WATCHER_INTERFACE => unknown_interface(&call, &iface),
                Ok(_) => {
                    let mut reply = call.method_return();
                    IterAppend::new(&mut reply).append_dict(&Signature::make::<String>(), &Signature::make::<Variant<bool>>(), |dict| {
                        for name in ["RegisteredStatusNotifierItems", "IsStatusNotifierHostRegistered", "ProtocolVersion"] {
                            dict.append_dict_entry(|entry| {
                                entry.append(name);
                                self.append_property(entry, name);
                            });
                        }
                    });
                    answer(&call, reply)
                }
                Err(e) => mismatch(&call, e),
            },
            (_, PEER, "GetMachineId") => match self.machine_id() {
                Some(id) => answer(&call, call.method_return().append1(id)),
                None => failure(&call, "org.freedesktop.DBus.Error.Failed", "Failed to retrieve UUID"),
            },
            // Ping on any path, UnknownMethod for the rest: every unmatched call gets that reply.
            _ => dbus::channel::default_reply(&call).map_or_else(|| answer(&call, refusal(&call)), |reply| answer(&call, reply)),
        }
    }

    /// Appends the variant holding property `name`; false (nothing appended) when there is none.
    fn append_property(&self, out: &mut IterAppend<'_>, name: &str) -> bool {
        match name {
            "RegisteredStatusNotifierItems" => out.append(Variant(&self.entries)),
            "IsStatusNotifierHostRegistered" => out.append(Variant(true)),
            "ProtocolVersion" => out.append(Variant(0i32)),
            _ => return false,
        }
        true
    }

    /// Registrations received since the last call: (service string, sender's unique name).
    pub fn take_registrations(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.registrations)
    }

    /// Applies the host's changes to RegisteredStatusNotifierItems; the signals to emit
    /// (StatusNotifierItemRegistered / …Unregistered, only while serving). `live`: the entries of the host's items now, so
    /// an item added and removed within one batch is neither listed nor announced, whatever the order of the two lists.
    pub fn publish(&mut self, changes: &Changes, live: &[String]) -> Vec<Message> {
        let mut signals = Vec::new();
        for gone in &changes.unregistered {
            if let Some(i) = self.entries.iter().position(|e| e == gone) {
                self.entries.remove(i);
                signals.push(("StatusNotifierItemUnregistered", gone.clone()));
            }
        }
        for new in changes.registered.iter().filter(|e| live.contains(e)) {
            if !self.entries.contains(new) {
                self.entries.push(new.clone());
                signals.push(("StatusNotifierItemRegistered", new.clone()));
            }
        }
        // Never more than the host holds (and so capped like it).
        self.entries.retain(|e| live.contains(e));
        if !self.serving {
            return Vec::new();
        }
        signals.into_iter().map(|(member, entry)| signal(member).append1(entry)).collect()
    }

    /// StatusNotifierHostRegistered, emitted once the name is ours (we are our own host).
    pub fn host_registered(&self) -> Message {
        signal("StatusNotifierHostRegistered")
    }
}

fn unknown_interface(call: &Message, iface: &str) -> Vec<Message> {
    failure(call, "org.freedesktop.DBus.Error.UnknownInterface", &format!("Unknown interface {iface}"))
}

#[allow(clippy::expect_used, reason = "the path and interface are constants and every caller passes a literal member name")]
fn signal(member: &str) -> Message {
    Message::new_signal(WATCHER_PATH, WATCHER_INTERFACE, member).expect("a constant path, interface and member")
}
