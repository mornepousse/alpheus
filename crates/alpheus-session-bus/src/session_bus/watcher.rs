//! The `org.kde.StatusNotifierWatcher` object, dispatched by hand on the incoming `dbus::Message`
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

use super::bus::refusal;
use super::codec::MAX_SERVICE;
use super::host::Changes;
use super::{WATCHER_INTERFACE, WATCHER_PATH};
use alpheus_sources_dbus::wire::names::PROPERTIES;
use dbus::Message;
use dbus::arg::{IterAppend, Variant};
use dbus::strings::{ErrorName, Signature};

const PEER: &str = "org.freedesktop.DBus.Peer";

const INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

/// The watcher's object as `Introspect` describes it: the exact text this object serves.
const INTROSPECTION: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node name="/StatusNotifierWatcher">
  <interface name="org.freedesktop.DBus.Introspectable">
    <method name="Introspect">
      <arg name="xml_data" type="s" direction="out"/>
    </method>
  </interface>
  <interface name="org.freedesktop.DBus.Properties">
    <method name="Get">
      <arg name="interface_name" type="s" direction="in"/>
      <arg name="property_name" type="s" direction="in"/>
      <arg name="value" type="v" direction="out"/>
    </method>
    <method name="GetAll">
      <arg name="interface_name" type="s" direction="in"/>
      <arg name="properties" type="a{sv}" direction="out"/>
    </method>
    <method name="Set">
      <arg name="interface_name" type="s" direction="in"/>
      <arg name="property_name" type="s" direction="in"/>
      <arg name="value" type="v" direction="in"/>
    </method>
    <signal name="PropertiesChanged">
      <arg name="interface_name" type="s"/>
      <arg name="changed_properties" type="a{sv}"/>
      <arg name="invalidated_properties" type="as"/>
    </signal>
  </interface>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierHost">
      <arg name="service" type="s" direction="in"/>
    </method>
    <method name="RegisterStatusNotifierItem">
      <arg name="service" type="s" direction="in"/>
    </method>
    <signal name="StatusNotifierHostRegistered">
    </signal>
    <signal name="StatusNotifierItemRegistered">
      <arg name="service" type="s"/>
    </signal>
    <signal name="StatusNotifierItemUnregistered">
      <arg name="service" type="s"/>
    </signal>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
    <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
  </interface>
</node>"#;

/// "/" as the contract serves it: `Introspectable` and the watcher's object as a child.
const ROOT_INTROSPECTION: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node name="/">
  <interface name="org.freedesktop.DBus.Introspectable">
    <method name="Introspect">
      <arg name="xml_data" type="s" direction="out"/>
    </method>
  </interface>
  <node name="StatusNotifierWatcher"/>
</node>"#;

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
    fn with_root(root: &std::path::Path) -> Watcher {
        Watcher { root: Some(root.to_path_buf()), ..Watcher::default() }
    }

    /// The machine-id: `/etc/machine-id`, then `/var/lib/dbus/machine-id`, 32 hex digits once trimmed.
    /// Read here, never through libdbus, which aborts the process when neither file exists.
    fn machine_id(&self) -> Option<String> {
        let root = self.root.as_deref().unwrap_or(std::path::Path::new("/"));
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

fn signal(member: &str) -> Message {
    Message::new_signal(WATCHER_PATH, WATCHER_INTERFACE, member).expect("a constant path, interface and member")
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::Variant;
    use dbus::message::MessageType;

    fn call(path: &str, interface: &str, member: &str) -> Message {
        let mut m = Message::new_method_call(":1.1", path, interface, member).unwrap();
        m.set_serial(7); // as received
        m.set_sender(Some(":1.42".into()));
        m
    }

    fn get(w: &mut Watcher, name: &str) -> Message {
        let r = w.handle(call(WATCHER_PATH, "org.freedesktop.DBus.Properties", "Get").append2(WATCHER_INTERFACE, name));
        assert_eq!(r.len(), 1);
        r.into_iter().next().unwrap()
    }

    fn error_name(mut m: Message) -> String {
        m.as_result().err().and_then(|e| e.name().map(String::from)).unwrap_or_default()
    }

    #[test]
    fn the_watcher_answers_what_clients_check() {
        let mut w = Watcher::new();
        w.set_serving(true);
        let r =
            w.handle(call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem").append1("/org/ayatana/NotificationItem/quill"));
        assert_eq!(r.iter().map(|m| m.msg_type()).collect::<Vec<_>>(), [MessageType::MethodReturn], "answered at once");
        assert_eq!(w.take_registrations(), [("/org/ayatana/NotificationItem/quill".to_string(), ":1.42".to_string())]);
        assert!(w.take_registrations().is_empty(), "taken once");
        assert!(get(&mut w, "IsStatusNotifierHostRegistered").read1::<Variant<bool>>().unwrap().0, "Chromium checks it");
        assert_eq!(get(&mut w, "ProtocolVersion").read1::<Variant<i32>>().unwrap().0, 0, "KDE checks it");
        let host = w.handle(call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierHost").append1("org.example.Host"));
        assert_eq!(host[0].msg_type(), MessageType::MethodReturn);
        let set = w.handle(call(WATCHER_PATH, "org.freedesktop.DBus.Properties", "Set").append3(
            WATCHER_INTERFACE,
            "ProtocolVersion",
            Variant(3i32),
        ));
        assert_eq!(error_name(set.into_iter().next().unwrap()), "org.freedesktop.DBus.Error.PropertyReadOnly");
        let elsewhere =
            w.handle(call("/", "org.freedesktop.DBus.Properties", "Set").append3(WATCHER_INTERFACE, "ProtocolVersion", Variant(3i32)));
        assert_ne!(
            error_name(elsewhere.into_iter().next().unwrap()),
            "org.freedesktop.DBus.Error.PropertyReadOnly",
            "the watcher's properties live at WATCHER_PATH only"
        );
        let introspect = w.handle(call(WATCHER_PATH, "org.freedesktop.DBus.Introspectable", "Introspect"));
        assert!(introspect[0].read1::<&str>().unwrap().contains("RegisterStatusNotifierItem"));
        let root = w.handle(call("/", "org.freedesktop.DBus.Introspectable", "Introspect"));
        assert!(root[0].read1::<&str>().unwrap().contains("StatusNotifierWatcher"), "the root lists the watcher");
        let bogus = w.handle(call(WATCHER_PATH, WATCHER_INTERFACE, "Bogus"));
        assert_eq!(error_name(bogus.into_iter().next().unwrap()), "org.freedesktop.DBus.Error.UnknownMethod");
        let mut quiet = call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem").append1(":1.42");
        quiet.set_no_reply(true);
        assert!(w.handle(quiet).is_empty(), "no reply when none is expected");
        assert_eq!(w.take_registrations().len(), 1, "but registered");
    }

    #[test]
    fn a_malformed_call_is_answered_with_its_error_name_and_text() {
        let mut w = Watcher::new();
        w.set_serving(true);
        let named = |w: &mut Watcher, m: Message| {
            let mut r = w.handle(m).into_iter().next().unwrap();
            r.as_result().err().map(|e| (e.name().unwrap_or("").to_string(), e.message().unwrap_or("").to_string())).unwrap()
        };
        let props = "org.freedesktop.DBus.Properties";
        let (name, text) = named(&mut w, call(WATCHER_PATH, props, "Get").append2("org.example.Other", "ProtocolVersion"));
        assert_eq!((name.as_str(), text.as_str()), ("org.freedesktop.DBus.Error.UnknownInterface", "Unknown interface org.example.Other"));
        let (name, text) = named(&mut w, call(WATCHER_PATH, props, "Get").append2(WATCHER_INTERFACE, "Nonesuch"));
        assert_eq!((name.as_str(), text.as_str()), ("org.freedesktop.DBus.Error.UnknownProperty", "Unknown property Nonesuch"));
        assert_eq!(
            named(&mut w, call(WATCHER_PATH, props, "Get").append2("", "ProtocolVersion")).0,
            "org.freedesktop.DBus.Error.UnknownInterface",
            "Get names its interface"
        );
        assert_eq!(
            named(&mut w, call(WATCHER_PATH, props, "GetAll").append1("org.example.Other")).0,
            "org.freedesktop.DBus.Error.UnknownInterface"
        );
        let (name, text) = named(&mut w, call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem").append1(7u32));
        assert_eq!(
            (name.as_str(), text.as_str()),
            ("org.freedesktop.DBus.Error.Failed", "D-Bus argument type mismatch at position 0: expected String, found u32")
        );
        let (name, text) = named(&mut w, call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierHost"));
        assert_eq!(
            (name.as_str(), text.as_str()),
            ("org.freedesktop.DBus.Error.Failed", "D-Bus argument type mismatch at position 0: expected String, found nothing")
        );
        assert_eq!(named(&mut w, call(WATCHER_PATH, props, "GetAll").append1(7u32)).0, "org.freedesktop.DBus.Error.Failed");
        assert_eq!(named(&mut w, call(WATCHER_PATH, props, "Get").append1(7u32)).0, "org.freedesktop.DBus.Error.Failed");
        assert!(w.take_registrations().is_empty());
    }

    #[test]
    fn get_all_answers_every_property_for_the_interface_or_an_empty_name() {
        let mut w = Watcher::new();
        w.set_serving(true);
        w.publish(
            &Changes { redraw: false, registered: vec![":1.42/StatusNotifierItem".into()], unregistered: vec![] },
            &[":1.42/StatusNotifierItem".into()],
        );
        for iface in [WATCHER_INTERFACE, ""] {
            let r = w.handle(call(WATCHER_PATH, "org.freedesktop.DBus.Properties", "GetAll").append1(iface));
            assert_eq!(r.len(), 1);
            let map: std::collections::HashMap<String, Variant<Box<dyn dbus::arg::RefArg>>> = r[0].read1().unwrap();
            let mut keys: Vec<_> = map.keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, ["IsStatusNotifierHostRegistered", "ProtocolVersion", "RegisteredStatusNotifierItems"], "for {iface:?}");
            assert_eq!(dbus::arg::cast::<bool>(&map["IsStatusNotifierHostRegistered"].0), Some(&true));
            assert_eq!(dbus::arg::cast::<i32>(&map["ProtocolVersion"].0), Some(&0));
            assert_eq!(
                dbus::arg::cast::<Vec<String>>(&map["RegisteredStatusNotifierItems"].0),
                Some(&vec![":1.42/StatusNotifierItem".to_string()])
            );
        }
    }

    #[test]
    fn peer_is_answered_on_every_path_as_before() {
        let root = machine_root(Some("0123456789abcdef0123456789abcdef\n"));
        let mut w = Watcher::with_root(&root.0);
        w.set_serving(true);
        let peer = "org.freedesktop.DBus.Peer";
        for path in [WATCHER_PATH, "/", "/nowhere"] {
            let r = w.handle(call(path, peer, "Ping"));
            assert_eq!(r.iter().map(|m| m.msg_type()).collect::<Vec<_>>(), [MessageType::MethodReturn], "Ping on {path}");
            let r = w.handle(call(path, peer, "GetMachineId"));
            assert_eq!(r.iter().map(|m| m.msg_type()).collect::<Vec<_>>(), [MessageType::MethodReturn], "GetMachineId on {path}");
        }
        let mut other = w.handle(call("/nowhere", peer, "Nothing")).into_iter().next().unwrap();
        let e = other.as_result().unwrap_err();
        assert_eq!((e.name(), e.message()), (Some("org.freedesktop.DBus.Error.UnknownMethod"), Some("Method does not exist")));
        let mut other = w.handle(call("/nowhere", "org.example.I", "M")).into_iter().next().unwrap();
        let e = other.as_result().unwrap_err();
        assert_eq!(
            (e.name(), e.message()),
            (Some("org.freedesktop.DBus.Error.UnknownMethod"), Some("Path, Interface, or Method does not exist"))
        );
        let mut quiet = call(WATCHER_PATH, peer, "Ping");
        quiet.set_no_reply(true);
        assert!(w.handle(quiet).is_empty());
    }

    /// A fixture root, removed on drop, holding `etc/machine-id` with `id` or no machine-id at all.
    struct Root(std::path::PathBuf);

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    static ROOTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    fn machine_root(id: Option<&str>) -> Root {
        let n = ROOTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = Root(std::env::temp_dir().join(format!("alpheus-machine-id-{}-{n}", std::process::id())));
        std::fs::create_dir_all(root.0.join("etc")).unwrap();
        if let Some(id) = id {
            std::fs::write(root.0.join("etc/machine-id"), id).unwrap();
        }
        root
    }

    fn machine_id_reply(w: &mut Watcher) -> Message {
        w.set_serving(true);
        w.handle(call("/", "org.freedesktop.DBus.Peer", "GetMachineId")).into_iter().next().unwrap()
    }

    #[test]
    fn get_machine_id_answers_the_file_without_libdbus() {
        let root = machine_root(Some("0123456789abcdef0123456789abcdef\n"));
        let mut r = machine_id_reply(&mut Watcher::with_root(&root.0));
        assert_eq!(r.as_result().unwrap().read1::<&str>().unwrap(), "0123456789abcdef0123456789abcdef");
    }

    #[test]
    fn get_machine_id_falls_back_on_the_dbus_copy() {
        let root = machine_root(None);
        std::fs::create_dir_all(root.0.join("var/lib/dbus")).unwrap();
        std::fs::write(root.0.join("var/lib/dbus/machine-id"), "fedcba9876543210fedcba9876543210\n").unwrap();
        let mut r = machine_id_reply(&mut Watcher::with_root(&root.0));
        assert_eq!(r.as_result().unwrap().read1::<&str>().unwrap(), "fedcba9876543210fedcba9876543210");
    }

    #[test]
    fn a_missing_or_malformed_machine_id_is_an_error_reply_not_an_abort() {
        for id in [None, Some(""), Some("not-a-machine-id\n")] {
            let root = machine_root(id);
            let r = machine_id_reply(&mut Watcher::with_root(&root.0));
            assert_eq!(error_name(r), "org.freedesktop.DBus.Error.Failed", "{id:?}");
        }
    }

    #[test]
    fn introspection_is_the_wire_contract() {
        let mut w = Watcher::new();
        w.set_serving(true);
        let xml = |w: &mut Watcher, path| {
            w.handle(call(path, "org.freedesktop.DBus.Introspectable", "Introspect"))[0].read1::<&str>().unwrap().to_string()
        };
        let object = xml(&mut w, WATCHER_PATH);
        assert!(object.contains("<node name=\"/StatusNotifierWatcher\">"));
        assert!(object.contains("<arg name=\"properties\" type=\"a{sv}\" direction=\"out\"/>"));
        assert!(object.contains("<arg name=\"invalidated_properties\" type=\"as\"/>"));
        assert!(!object.contains("DBus.Peer"), "the contract never lists Peer");
        let root = xml(&mut w, "/");
        assert!(root.contains("<node name=\"/\">") && root.contains("org.freedesktop.DBus.Introspectable"));
        assert!(root.contains("<node name=\"StatusNotifierWatcher\"/>"));
    }

    #[test]
    fn an_oversized_registration_is_answered_but_never_kept() {
        let mut w = Watcher::new();
        w.set_serving(true);
        let huge = "a.".repeat(512 * 1024);
        let r = w.handle(call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem").append1(huge));
        assert_eq!(r[0].msg_type(), MessageType::MethodReturn, "still answered");
        assert!(w.take_registrations().is_empty(), "never queued for the host");
        let longest = "a".repeat(MAX_SERVICE);
        w.handle(call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem").append1(longest));
        assert_eq!(w.take_registrations().len(), 1, "the bound itself passes");
    }

    #[test]
    fn nothing_is_served_while_another_watcher_owns_the_name() {
        let mut w = Watcher::new();
        assert!(!w.is_serving());
        let r = w.handle(call(WATCHER_PATH, WATCHER_INTERFACE, "RegisterStatusNotifierItem").append1(":1.42"));
        assert_eq!(error_name(r.into_iter().next().unwrap()), "org.freedesktop.DBus.Error.UnknownMethod");
        assert!(w.take_registrations().is_empty());
        let changes = Changes { redraw: true, registered: vec![":1.42/StatusNotifierItem".into()], unregistered: vec![] };
        assert!(w.publish(&changes, &[":1.42/StatusNotifierItem".into()]).is_empty(), "no signal while host-only");
        w.set_serving(true);
        let list = get(&mut w, "RegisteredStatusNotifierItems").read1::<Variant<Vec<String>>>().unwrap().0;
        assert_eq!(list, [":1.42/StatusNotifierItem"], "the list kept up to date meanwhile");
    }

    #[test]
    fn publish_keeps_the_list_and_emits_while_serving() {
        let mut w = Watcher::new();
        w.set_serving(true);
        let entry = "org.kde.StatusNotifierItem-4242-1/StatusNotifierItem".to_string();
        let added = w.publish(
            &Changes { redraw: false, registered: vec![entry.clone(), entry.clone()], unregistered: vec![] },
            std::slice::from_ref(&entry),
        );
        assert_eq!(added.len(), 1, "a duplicate entry is one");
        assert_eq!(added[0].member().as_deref(), Some("StatusNotifierItemRegistered"));
        assert_eq!(added[0].read1::<&str>().unwrap(), entry);
        let removed = w.publish(&Changes { redraw: true, registered: vec![], unregistered: vec![entry.clone(), "unknown".into()] }, &[]);
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].member().as_deref(), Some("StatusNotifierItemUnregistered"));
        assert!(get(&mut w, "RegisteredStatusNotifierItems").read1::<Variant<Vec<String>>>().unwrap().0.is_empty());
        assert_eq!(w.host_registered().member().as_deref(), Some("StatusNotifierHostRegistered"));
    }

    #[test]
    fn an_item_added_and_removed_in_one_batch_is_neither_listed_nor_announced() {
        let mut w = Watcher::new();
        w.set_serving(true);
        let gone = ":1.9/StatusNotifierItem".to_string();
        let both = Changes { redraw: false, registered: vec![gone.clone()], unregistered: vec![gone.clone()] };
        assert!(w.publish(&both, &[]).is_empty(), "no Registered for an item that is already gone");
        assert!(get(&mut w, "RegisteredStatusNotifierItems").read1::<Variant<Vec<String>>>().unwrap().0.is_empty());
    }
}
