//! The list of `guardrails.rs`'s guard on the `dbus` crate: data only, kept out of the suite's file so that
//! it stays under its size ceiling.

/// The files that may name the `dbus` crate: the system bus's, the acting connections of Bluetooth
/// (`bt_act/mod.rs`) and the charge limit (`features/battery/charge/act/mod.rs`), and the tray's four (connection, codec, watcher, router).
pub const DBUS_FILES: [&str; 10] = [
    "alpheus-sources-dbus/wire/dbusrs_bus/mod.rs",
    "alpheus-sources-dbus/wire/dbusrs_bus/errors.rs",
    "alpheus-sources-dbus/wire/dbusrs_bus/messages.rs",
    "alpheus-sources-dbus/wire/dbusrs_bus/replies.rs",
    "alpheus-sources-dbus/bluetooth/bt_act/mod.rs",
    "alpheus-sources-dbus/battery/charge/act/mod.rs",
    "alpheus-session-bus/session_bus/bus/mod.rs",
    "alpheus-session-bus/session_bus/codec/mod.rs",
    "alpheus-session-bus/session_bus/watcher.rs",
    "alpheus-session-bus/session_bus/router.rs",
];
