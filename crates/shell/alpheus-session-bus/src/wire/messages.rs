//! The messages the connection sends: a `Call` as its one message, the server's replies and signals.

use crate::wire::Message;
use crate::wire::call::method::Method;
use crate::wire::call::property::Property;
use crate::wire::call::{Call, DBUS, MENU_PROPERTIES};
use crate::wire::names::{
    APPEARANCE_NAMESPACE, CAPABILITIES, COLOR_SCHEME_KEY, ITEM_INTERFACE, MPRIS_INTERFACE, MPRIS_PLAYER_INTERFACE, NOTIFICATIONS_INTERFACE,
    NOTIFICATIONS_NAME, NOTIFICATIONS_PATH, PORTAL_NAME, SERVER_NAME, SERVER_VENDOR, SPEC_VERSION, SYSTEMD_MANAGER, WATCHER_INTERFACE,
    WATCHER_NAME,
};
use dbus::arg::Variant;
use dbus::strings::ErrorName;

pub const DBUS_NAME_FLAG_DO_NOT_QUEUE: u32 = 4;

/// RequestName's flags for the notification server: none. It queues behind an owner (mako) instead
/// of failing, never takes the name from it, and never lets a later client take it from us.
pub const NOTIFICATIONS_NAME_FLAGS: u32 = 0;

/// The only place a tray call message is built (auto-start off; no_reply for `Event`).
/// Destinations are unique names from the bus and paths are checked when an
/// item registers (`host::split_service`) or typed `o` on the wire: a call
/// that libdbus would refuse to build is a bug, not an application's doing.
/// So is a call to a well-known name (it could change hands between two
/// calls): debug builds assert it never happens.
/// The portal is the one well-known destination: a one-shot read with auto-start off;
/// if the name changes hands, `SettingChanged` (a rule on the well-known sender) follows the new owner.
pub fn message(call: &Call) -> Message {
    let method = call.method();
    let (destination, path) = call.target();
    debug_assert!(
        destination.starts_with(':') || destination == DBUS || destination == PORTAL_NAME,
        "tray call {method:?} to {destination}: not a unique name, the bus driver nor the portal"
    );
    #[allow(clippy::panic, reason = "destination and path were checked before they reached a Call: a refusal is a bug (see above)")]
    let m = Message::new_method_call(destination, path, method.interface(), method.name())
        .unwrap_or_else(|e| panic!("tray call {method:?} to {destination} {path}: {e}"));
    let mut m = match call {
        Call::Get { property: Property::Item(p), .. } => m.append2(ITEM_INTERFACE, p.name()),
        Call::Get { property: Property::RegisteredItems, .. } => m.append2(WATCHER_INTERFACE, "RegisteredStatusNotifierItems"),
        Call::Get { property: Property::NFailedUnits, .. } => m.append2(SYSTEMD_MANAGER, "NFailedUnits"),
        Call::Activate { x, y, .. } | Call::SecondaryActivate { x, y, .. } | Call::ContextMenu { x, y, .. } => m.append2(*x, *y),
        Call::Scroll { delta, orientation, .. } => m.append2(*delta, orientation.name()),
        Call::AboutToShow { id, .. } => m.append1(*id),
        Call::GetLayout { parent, .. } => m.append3(*parent, 1i32, &MENU_PROPERTIES[..]),
        Call::Event { id, timestamp, .. } => m.append3(*id, "clicked", Variant(0i32)).append1(*timestamp),
        Call::RequestName => m.append2(WATCHER_NAME, DBUS_NAME_FLAG_DO_NOT_QUEUE),
        Call::RequestNotifications => m.append2(NOTIFICATIONS_NAME, NOTIFICATIONS_NAME_FLAGS),
        Call::GetNameOwner { name } | Call::GetConnectionUnixProcessID { name } => m.append1(name.as_str()),
        Call::AddMatch { rule } | Call::RemoveMatch { rule } => m.append1(rule.as_str()),
        Call::RegisterStatusNotifierHost { host, .. } => m.append1(host.as_str()),
        Call::ReadOne => m.append2(APPEARANCE_NAMESPACE, COLOR_SCHEME_KEY),
        Call::PlayerGetAll { .. } => m.append1(MPRIS_PLAYER_INTERFACE),
        Call::PlayerIdentity { .. } => m.append2(MPRIS_INTERFACE, "Identity"),
        Call::PlayerMetadata { .. } => m.append2(MPRIS_PLAYER_INTERFACE, "Metadata"),
        Call::PlayerPosition { .. } => m.append2(MPRIS_PLAYER_INTERFACE, "Position"),
        Call::PlayerSeek { offset_us, .. } => m.append1(*offset_us),
        Call::ListNames | Call::PlayerControl { .. } | Call::SubscribeUnits { .. } => m,
    };
    m.set_auto_start(false);
    if method == Method::Event {
        m.set_no_reply(true);
    }
    m
}

/// UnknownMethod answer to a call the daemon does not serve (never left unanswered).
pub fn refusal(call: &Message) -> Message {
    call.error(&ErrorName::from("org.freedesktop.DBus.Error.UnknownMethod"), c"alpheus serves no such call")
}

/// Notify's answer: the id, sent even when no bubble shows.
pub fn notify_reply(call: &Message, id: u32) -> Message {
    call.method_return().append1(id)
}

/// GetCapabilities's answer: CAPABILITIES, an `as`.
pub fn capabilities_reply(call: &Message) -> Message {
    call.method_return().append1(&CAPABILITIES[..])
}

/// GetServerInformation's answer: `(SERVER_NAME, SERVER_VENDOR, the crate's version, SPEC_VERSION)`.
pub fn server_info_reply(call: &Message) -> Message {
    call.method_return().append2(SERVER_NAME, SERVER_VENDOR).append2(env!("CARGO_PKG_VERSION"), SPEC_VERSION)
}

/// An answer with no body: CloseNotification's, whatever the id.
pub fn empty_reply(call: &Message) -> Message {
    call.method_return()
}

/// `NotificationClosed(id, reason)`, broadcast as mako does (1 expired, 2 dismissed, 3 closed by call).
pub fn closed_signal(id: u32, reason: u32) -> Option<Message> {
    Some(notifications_signal("NotificationClosed")?.append2(id, reason))
}

/// `ActionInvoked(id, key)`, broadcast: the key as the client sent it.
pub fn invoked_signal(id: u32, key: &str) -> Option<Message> {
    Some(notifications_signal("ActionInvoked")?.append2(id, key))
}

/// A signal on the Notifications object. Its path, interface and member are constants libdbus
/// accepts; were one ever refused, the signal is dropped (and logged), never a panic.
fn notifications_signal(member: &str) -> Option<Message> {
    Message::new_signal(NOTIFICATIONS_PATH, NOTIFICATIONS_INTERFACE, member)
        .inspect_err(|_| alpheus_base::log::write(&format!("notifications: {member} not built")))
        .ok()
}

#[cfg(any(test, feature = "testing"))]
#[allow(clippy::unwrap_used, reason = "test helpers: a broken message must fail its test")]
pub mod testing {
    use super::*;
    use crate::wire::call::call_id::CallId;
    use crate::wire::call::method::Method;
    use crate::wire::outbox::Outbox;
    use dbus::arg::Variant;
    use std::collections::BTreeMap;

    /// Records every call; ids count from 1. The allowlist test reads `calls` and `sent`.
    #[derive(Default)]
    pub struct FakeOutbox {
        pub calls: Vec<(CallId, Call)>,
        pub sent: Vec<Call>,
        last: u32,
    }

    impl Outbox for FakeOutbox {
        fn call(&mut self, call: Call) -> CallId {
            self.last += 1;
            let id = CallId(self.last);
            self.calls.push((id, call));
            id
        }

        fn send(&mut self, call: Call) {
            self.sent.push(call);
        }
    }

    impl FakeOutbox {
        /// Ids of the calls whose method is `m`, in order.
        pub fn ids(&self, m: Method) -> Vec<CallId> {
            self.calls.iter().filter(|(_, c)| c.method() == m).map(|(id, _)| *id).collect()
        }

        /// The calls recorded since the last `take`, removed (ids keep counting).
        pub fn take(&mut self) -> Vec<(CallId, Call)> {
            std::mem::take(&mut self.calls)
        }
    }
    /// A plain `Notify("Fictional", 0, "", summary, "", [], {}, -1)` as the bus delivers it, for the
    /// consumer's tests (notifications.rs names no dbus type).
    pub fn notify_call(summary: &str) -> Message {
        let mut m = Message::new_method_call(":1.1", NOTIFICATIONS_PATH, NOTIFICATIONS_INTERFACE, "Notify")
            .unwrap()
            .append3("Fictional", 0u32, "")
            .append3(summary, "", Vec::<String>::new())
            .append2(BTreeMap::<String, Variant<u8>>::new(), -1i32);
        m.set_serial(9);
        m.set_sender(Some(":1.42".into()));
        m
    }

    /// The same Notify, critical (`urgency` 2).
    pub fn critical_notify_call(summary: &str) -> Message {
        let hints: BTreeMap<String, Variant<u8>> = [("urgency".to_string(), Variant(2u8))].into();
        let mut m = Message::new_method_call(":1.1", NOTIFICATIONS_PATH, NOTIFICATIONS_INTERFACE, "Notify")
            .unwrap()
            .append3("Fictional", 0u32, "")
            .append3(summary, "", Vec::<String>::new())
            .append2(hints, -1i32);
        m.set_serial(9);
        m.set_sender(Some(":1.42".into()));
        m
    }
}
