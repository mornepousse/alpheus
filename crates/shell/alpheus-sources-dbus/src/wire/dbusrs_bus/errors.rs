//! D-Bus errors turned into `io::Error`s: an absence, a service gone, a lost connection.

use crate::wire::outage::service_gone;

use std::io;

/// D-Bus errors meaning "nothing there": the service or the object is gone (or a match rule, on
/// a RemoveMatch).
const ABSENT: [&str; 5] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.MatchRuleNotFound",
];

/// Of ABSENT, the service itself gone (`service_gone`).
const SERVICE_GONE: [&str; 2] = ["org.freedesktop.DBus.Error.ServiceUnknown", "org.freedesktop.DBus.Error.NameHasNoOwner"];

pub fn kind_of(error_name: &str) -> io::ErrorKind {
    if ABSENT.contains(&error_name) { io::ErrorKind::NotFound } else { io::ErrorKind::Other }
}

pub(super) fn unexpected(what: &str) -> io::Error {
    io::Error::other(format!("unexpected reply: {what}"))
}

/// A failed call, by the D-Bus error libdbus reports: an absence
/// (`kind_of`), a timeout (`NoReply`), the connection gone
/// (`Disconnected`), or anything else — an outage.
pub(super) fn error(e: dbus::Error) -> io::Error {
    let name = e.name().unwrap_or("");
    let text = format!("{name}: {}", e.message().unwrap_or(""));
    if SERVICE_GONE.contains(&name) {
        return service_gone(text);
    }
    let kind = match name {
        "org.freedesktop.DBus.Error.NoReply" | "org.freedesktop.DBus.Error.Timeout" => io::ErrorKind::TimedOut,
        "org.freedesktop.DBus.Error.Disconnected" => io::ErrorKind::UnexpectedEof,
        // A profile NetworkManager will not show this user (GetSettings): not ours.
        "org.freedesktop.NetworkManager.Settings.PermissionDenied" => io::ErrorKind::PermissionDenied,
        // GetAll of an interface the object no longer has (BlueZ, after InterfacesRemoved): the
        // interface is gone, which `bt.rs` reads as the device gone. Never logged as an absence.
        "org.freedesktop.DBus.Error.InvalidArgs" => io::ErrorKind::InvalidInput,
        _ => kind_of(name),
    };
    io::Error::new(kind, text)
}

/// A failed call's outcome, `error` reduced further by whether the
/// connection itself is still there afterwards. A disconnect while a call
/// is outstanding can complete it with `NoReply` — the same error name a
/// silent-but-alive service's timeout also uses (`errors_are_told_by_their_name`)
/// — which `error` alone would read back as `TimedOut`, an outage
/// `read_all` would blame on just that one domain (`Outage::Domain`).
/// `connected` wins over the error's own name: not connected always means
/// `UnexpectedEof`, so `read_all` reports `Outage::Bus` instead — the
/// whole state is stale, not just this call's.
pub(super) fn call_error(e: dbus::Error, connected: bool) -> io::Error {
    if connected { error(e) } else { io::Error::new(io::ErrorKind::UnexpectedEof, "system bus closed mid-call") }
}
