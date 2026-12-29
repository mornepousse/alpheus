//! Where the session bus is: the address of the environment, or the runtime folder's socket.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io;
use std::path::Path;

/// The session bus address, pure: `var("DBUS_SESSION_BUS_ADDRESS")` if set, non-empty
/// and free of any `autolaunch:` entry, else "unix:path=<XDG_RUNTIME_DIR>/bus" when `exists` says that
/// socket is there, else None. An address list naming `autolaunch:` anywhere is ignored whole: libdbus
/// would fall back to it, i.e. run `dbus-launch`.
pub fn session_address(var: impl Fn(&str) -> Option<OsString>, exists: impl Fn(&Path) -> bool) -> Option<String> {
    let launches = |a: &OsString| a.to_string_lossy().split(';').any(|entry| entry.trim().starts_with("autolaunch:"));
    if let Some(a) = var("DBUS_SESSION_BUS_ADDRESS").filter(|a| !a.is_empty() && !launches(a)) {
        return Some(a.to_string_lossy().into_owned());
    }
    runtime_bus_address(var, exists)
}

/// "unix:path=<XDG_RUNTIME_DIR>/bus" when `exists` says that socket is there, else None: the half of
/// `session_address` that never reads `DBUS_SESSION_BUS_ADDRESS`, reused by `session()` to retry once
/// libdbus rejects the variable's address (a malformed or stale value some other program left behind).
pub(super) fn runtime_bus_address(var: impl Fn(&str) -> Option<OsString>, exists: impl Fn(&Path) -> bool) -> Option<String> {
    let socket = Path::new(&var("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?).join("bus");
    exists(&socket).then(|| format!("unix:path={}", escape_address_value(&socket.to_string_lossy())))
}

/// Percent-escapes `s` for a D-Bus address's `path=` value (D-Bus Specification, "Server Addresses"):
/// every byte outside `[-0-9A-Za-z_/.]` becomes `%XX`, so a runtime directory with an unusual byte
/// (a space, a comma, anything `;`/`:`/`=`-like that the address grammar itself uses) still yields an
/// address libdbus parses as one path, not several fields.
fn escape_address_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'/' | b'.') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// `session()`'s logic, with the environment and the connection attempt both injected: testable
/// without a real bus. Tries the variable's (or the runtime socket's, when the variable is absent)
/// address first; if `open` rejects it and the runtime socket exists and differs, retries there once
/// (a malformed or stale `DBUS_SESSION_BUS_ADDRESS` must not strand the tray when the ordinary socket
/// would have worked).
pub(super) fn session_with<T>(
    var: impl Fn(&str) -> Option<OsString>,
    exists: impl Fn(&Path) -> bool,
    mut open: impl FnMut(&str) -> io::Result<T>,
) -> io::Result<T> {
    let Some(address) = session_address(&var, &exists) else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no usable DBUS_SESSION_BUS_ADDRESS and no $XDG_RUNTIME_DIR/bus"));
    };
    match open(&address) {
        Ok(bus) => Ok(bus),
        Err(e) => match runtime_bus_address(&var, &exists) {
            Some(fallback) if fallback != address => open(&fallback),
            _ => Err(e),
        },
    }
}
