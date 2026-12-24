//! What an item registers under: its bus name and its object path, checked, and the match rules made of them.

use crate::wire::names::DEFAULT_ITEM_PATH;
use crate::wire::names::ITEM_INTERFACE;

/// A D-Bus object path: "/" or "/a/b_c", nothing else (libdbus refuses to address anything else).
pub(super) fn is_object_path(p: &str) -> bool {
    p == "/"
        || (p.len() <= 1024
            && p.starts_with('/')
            && p[1..].split('/').all(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')))
}

/// A D-Bus bus name: ":1.42", or "org.example.App-1" (two elements or more, none starting with a digit).
pub(super) fn is_bus_name(n: &str) -> bool {
    // The length first, in O(1): a megabyte of dots must never be walked, let alone collected.
    if n.len() > 255 {
        return false;
    }
    let (unique, rest) = match n.strip_prefix(':') {
        Some(r) => (true, r),
        None => (false, n),
    };
    let mut elements = 0;
    for e in rest.split('.') {
        let valid = !e.is_empty()
            && e.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            && (unique || !e.as_bytes()[0].is_ascii_digit());
        if !valid {
            return false;
        }
        elements += 1;
    }
    elements >= 2
}

/// The three registration forms: a bus name → (name, DEFAULT_ITEM_PATH); a path alone →
/// (sender, path); "name/path" → split at the first '/'. None: empty, or a path with no sender —
/// and a name or path D-Bus would not accept (nothing is ever sent to it).
pub fn split_service(service: &str, sender: &str) -> Option<(String, String)> {
    let (name, path) = match service.find('/') {
        Some(0) => (sender, service),
        Some(i) => (&service[..i], &service[i..]),
        None => (service, DEFAULT_ITEM_PATH),
    };
    (is_bus_name(name) && is_object_path(path)).then(|| (name.to_string(), path.to_string()))
}

/// The NameOwnerChanged rule narrowed to one name (arg0), and the per-item signal rule (sender, interface).
pub fn owner_rule(name: &str) -> String {
    format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{name}'")
}

pub fn item_rule(owner: &str) -> String {
    format!("type='signal',sender='{owner}',interface='{ITEM_INTERFACE}'")
}
