//! Open folder: the file's URI for `gdbus`'s `ShowItems` and for a user action's `{uri}`.

use std::fmt::Write;

/// `file://` plus the path, every byte percent-encoded except `A-Z a-z 0-9 - . _ ~ /`: the result
/// holds no quote, space or `%` that is not an escape, so it sits inside a D-Bus string literal
/// as one element.
pub fn path_uri(path: &str) -> String {
    let mut uri = String::with_capacity(7 + path.len());
    uri.push_str("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(char::from(b));
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

#[cfg(test)]
mod tests;
