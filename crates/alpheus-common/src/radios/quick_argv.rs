//! The exact command lines of the quick panel's radio, keyboard backlight, Wi-Fi and VPN rows,
//! built once for the two sides that run them: the daemon's panel and the control center.
//!
//! Never:
//! - run anything: each function returns the argv, and the caller sends it to its own executor;
//! - build a line the panel does not (a second copy of these would drift: the control center's
//!   `ALLOWED` list in its guardrails names the programs, and each task asserts its exact line).
//!
//! See: docs/features/quick-settings.md, docs/features/control-center.md.

use std::io;
use std::path::{Path, PathBuf};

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

/// What Enter on a Wi-Fi network runs, by its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiEnter<'a> {
    Disconnect { uuid: &'a str },
    Saved { uuid: &'a str },
    Open { ssid: &'a str },
    Secured { ssid: &'a str },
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

/// The Wi-Fi QR program, shipped beside the daemon.
pub const PROGRAM: &str = "alpheus-wifi-qr";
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

#[cfg(test)]
mod tests {
    use super::*;

    fn line(v: Vec<String>) -> String {
        v.join(" ")
    }

    #[test]
    fn argv_of_each_kind() {
        assert_eq!(line(airplane_argv(true)), "rfkill block wlan bluetooth wwan");
        assert_eq!(line(airplane_argv(false)), "rfkill unblock wlan bluetooth wwan");
        assert_eq!(line(kbd_argv("tpacpi::kbd_backlight", 2)), "brightnessctl --class=leds --device=tpacpi::kbd_backlight set 2");
        assert_eq!(line(wifi_enter_argv(WifiEnter::Disconnect { uuid: "u-1" })), "nmcli connection down uuid u-1");
        assert_eq!(line(wifi_enter_argv(WifiEnter::Saved { uuid: "u-1" })), "nmcli connection up uuid u-1");
        assert_eq!(line(wifi_enter_argv(WifiEnter::Open { ssid: "cafe-guest" })), "nmcli device wifi connect cafe-guest");
        assert_eq!(line(wifi_enter_argv(WifiEnter::Secured { ssid: "home-5g" })), "nmcli --ask device wifi connect home-5g");
        assert_eq!(line(vpn_argv("u-2", true)), "nmcli connection up uuid u-2");
        assert_eq!(line(vpn_argv("u-2", false)), "nmcli connection down uuid u-2");
    }

    #[test]
    fn a_network_that_looks_like_an_option_is_one_element() {
        let v = wifi_enter_argv(WifiEnter::Open { ssid: "-x a b" });
        assert_eq!(v.last().map(String::as_str), Some("-x a b"));
        assert_eq!(v.len(), 5);
    }

    #[test]
    fn a_control_character_is_refused() {
        for ssid in ["a\nb", "a\rb", "a\x1bb", "a\x7fb", "a\0b"] {
            assert!(refused(ssid.as_bytes()), "{ssid:?}");
        }
        assert!(!refused("café wifi".as_bytes()));
    }

    /// nmcli reads a BSSID-looking SSID as a BSSID, and h, he, hel, help as help.
    #[test]
    fn bssid_and_help_lookalikes_are_refused() {
        for ssid in ["00:00:5E:00:53:01", "00-00-5e-00-53-01", "0:0:5E:0:53:1", "h", "he", "hel", "help"] {
            assert!(refused(ssid.as_bytes()), "{ssid}");
        }
        for ssid in ["helpdesk", "Help", "00:00:5E:00:53", "00:00:5E:00:53:0G", "Maison-Test:01"] {
            assert!(!refused(ssid.as_bytes()), "{ssid}");
        }
    }

    #[test]
    fn the_qr_program_is_beside_the_executable() {
        let dir = std::env::temp_dir().join(format!("alpheus-share-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let exe = || Ok(dir.join("alpheus-demon"));
        assert_eq!(qr_path(exe()), Some(dir.join(PROGRAM)), "no stat");
        assert_eq!(qr_program(exe(), Path::is_file), None, "absent");
        std::fs::write(dir.join(PROGRAM), b"").expect("a file");
        assert_eq!(qr_program(exe(), Path::is_file), Some(dir.join(PROGRAM)));
        assert_eq!(qr_program(Err(io::Error::other("no exe")), |_| true), None, "no executable path");
        assert_eq!(qr_path(Err(io::Error::other("no exe"))), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
