//! The exact command lines of the quick panel's radio, keyboard backlight, Wi-Fi and VPN rows,
//! built once for the two sides that run them: the daemon's panel and the control center.
//!
//! Never:
//! - run anything: each function returns the argv, and the caller sends it to its own executor;
//! - build a line the panel does not (a second copy of these would drift: the control center's
//!   `ALLOWED` list in its guardrails names the programs, and each task asserts its exact line).
//!
//! See: docs/features/quick-settings.md, docs/features/control-center.md.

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
}
