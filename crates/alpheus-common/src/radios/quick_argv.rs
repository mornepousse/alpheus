//! The exact command lines of the quick panel's radio, backlight, Wi-Fi and VPN rows.
//!
//! They are built once for the two sides that run them: the daemon's panel and the control center.
//!
//! Never:
//! - run anything: each function returns the argv, and the caller sends it to its own executor;
//! - build a line the panel does not (a second copy of these would drift: the control center's
//!   `ALLOWED` list in its guardrails names the programs, and each task asserts its exact line).
//!
//! See: docs/features/quick-settings.md, docs/features/control-center.md.

use std::io;
use std::path::{Path, PathBuf};

/// The Wi-Fi QR program, shipped beside the daemon.
pub const PROGRAM: &str = "alpheus-wifi-qr";

/// What Enter on a Wi-Fi network runs, by its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiEnter<'a> {
    Disconnect { uuid: &'a str },
    Saved { uuid: &'a str },
    Open { ssid: &'a str },
    Secured { ssid: &'a str },
}

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| (*s).to_string()).collect()
}

/// `rfkill block|unblock wlan bluetooth wwan`: the three types in one command, by type (never an
/// index). Leaving airplane mode unblocks all three, whatever was on before.
pub fn airplane_argv(block: bool) -> Vec<String> {
    argv(&["rfkill", if block { "block" } else { "unblock" }, "wlan", "bluetooth", "wwan"])
}

/// `brightnessctl --class=leds --device=<name> set N`: the device's own level, never a percent.
pub fn kbd_argv(device: &str, level: u8) -> Vec<String> {
    vec!["brightnessctl".into(), "--class=leds".into(), format!("--device={device}"), "set".into(), level.to_string()]
}

/// The exact `nmcli` line of each kind: `connection down|up uuid <u>`, `device wifi connect <ssid>`,
/// and `--ask device wifi connect <ssid>` (the password on standard input). The network is one argv
/// element, whole, whatever its name looks like.
pub fn wifi_enter_argv(e: WifiEnter<'_>) -> Vec<String> {
    match e {
        WifiEnter::Disconnect { uuid } => argv(&["nmcli", "connection", "down", "uuid", uuid]),
        WifiEnter::Saved { uuid } => argv(&["nmcli", "connection", "up", "uuid", uuid]),
        WifiEnter::Open { ssid } => argv(&["nmcli", "device", "wifi", "connect", ssid]),
        WifiEnter::Secured { ssid } => argv(&["nmcli", "--ask", "device", "wifi", "connect", ssid]),
    }
}

/// `nmcli connection up|down uuid <uuid>`.
pub fn vpn_argv(uuid: &str, up: bool) -> Vec<String> {
    argv(&["nmcli", "connection", if up { "up" } else { "down" }, "uuid", uuid])
}

/// An SSID that cannot be one nmcli argument as it is: empty, holding a control character (NUL, newline...), starting with `-`
/// (read as an option), not UTF-8, or one nmcli reads as something else: `h`, `he`, `hel`, `help`
/// (the word help), or six hexadecimal groups (a BSSID). See docs/decisions.md, "An SSID that nmcli
/// would misread is never passed to it".
pub fn refused(ssid: &[u8]) -> bool {
    ssid.is_empty()
        || ssid.iter().any(u8::is_ascii_control)
        || ssid.first() == Some(&b'-')
        || std::str::from_utf8(ssid).is_err()
        || b"help".starts_with(ssid)
        || looks_like_bssid(ssid)
}

/// Six groups of one or two hexadecimal digits, joined by ':' or '-' (as libnm parses a BSSID).
fn looks_like_bssid(ssid: &[u8]) -> bool {
    // Tried once for each separator; `groups` counts the groups seen while `all` checks each one.
    b":-".iter().any(|sep| {
        let mut groups = 0;
        ssid.split(|b| b == sep).all(|g| {
            groups += 1;
            (1..=2).contains(&g.len()) && g.iter().all(u8::is_ascii_hexdigit)
        }) && groups == 6
    })
}

/// The QR program beside the running executable `exe`, without asking whether it exists.
pub fn qr_path(exe: io::Result<PathBuf>) -> Option<PathBuf> {
    exe.ok()?.parent().map(|dir| dir.join(PROGRAM)).filter(|p| p.to_str().is_some())
}

/// The QR program, when it exists (`exists` is the one stat, at the panel's open).
pub fn qr_program(exe: io::Result<PathBuf>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    qr_path(exe).filter(|p| exists(p))
}

/// The program's command line for the connection `uuid`.
pub fn share_argv(program: &Path, uuid: &str) -> Vec<String> {
    vec![program.to_string_lossy().into_owned(), "--uuid".into(), uuid.into()]
}
