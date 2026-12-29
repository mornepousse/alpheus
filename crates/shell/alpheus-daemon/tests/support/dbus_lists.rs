//! The list of `guardrails.rs`'s guard on the `dbus` crate: data only, kept out of the suite's file so that
//! it stays under its size ceiling.

/// The files that may name the `dbus` crate: the system bus's, the acting connections of Bluetooth
/// (`bt_act/mod.rs`) and the charge limit (`features/battery/charge/act/mod.rs`), and the tray's four (connection, codec, watcher, router).
pub const DBUS_FILES: [&str; 17] = [
    "alpheus-sources-dbus/wire/dbusrs_bus/mod.rs",
    "alpheus-sources-dbus/wire/dbusrs_bus/errors.rs",
    "alpheus-sources-dbus/wire/dbusrs_bus/messages.rs",
    "alpheus-sources-dbus/wire/dbusrs_bus/replies.rs",
    "alpheus-sources-dbus/bluetooth/bt_act/mod.rs",
    "alpheus-sources-dbus/battery/charge/act/mod.rs",
    "alpheus-session-bus/wire/mod.rs",
    "alpheus-session-bus/wire/messages.rs",
    "alpheus-session-bus/wire/session_bus.rs",
    "alpheus-session-bus/codec/mod.rs",
    "alpheus-session-bus/codec/reply.rs",
    "alpheus-session-bus/codec/values.rs",
    "alpheus-session-bus/codec/inbound.rs",
    "alpheus-session-bus/codec/signal.rs",
    "alpheus-session-bus/codec/menu/layout.rs",
    "alpheus-session-bus/codec/menu/menu_props.rs",
    "alpheus-session-bus/tray/watcher.rs",
];
