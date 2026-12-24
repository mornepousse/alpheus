//! Network: NetworkManager via nmcli ("terse" mode -t).
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

use super::{BResult, run_ok, unparsable};
use crate::exec::Executor;
use crate::radios::quick_argv::vpn_argv;
use std::sync::Arc;

mod wifi;
mod wifi_enter;

pub use wifi::{Enter, SAVED_MAX, WIFI_MAX, WifiEnterOwned, WifiNetwork, WifiSecurity};
pub use wifi_enter::{EnterKind, EnterView, enter_kind};

const TOOL: &str = "nmcli";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub name: String,
    /// Readable label: Wi-Fi, Ethernet, WireGuard…
    pub kind: String,
    pub device: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetStatus {
    pub wifi_enabled: bool,
    pub active: Vec<Connection>,
}

/// A saved VPN or WireGuard profile, as the quick panel lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnProfile {
    pub name: String,
    pub uuid: String,
    pub active: bool,
}

/// The profiles the VPN section lists, at most.
pub const VPN_MAX: usize = 16;

pub trait Network: Send + Sync {
    fn status(&self) -> BResult<NetStatus>;
    fn set_wifi(&self, on: bool) -> BResult<()>;
    /// The saved `vpn` and `wireguard` profiles, the active ones first, then by name, at most `VPN_MAX`.
    fn vpn_profiles(&self) -> BResult<Vec<VpnProfile>>;
    /// Brings a profile up or down (`nmcli connection up|down uuid <uuid>`, the panel's line).
    fn vpn_set(&self, uuid: &str, up: bool) -> BResult<()>;
    /// The Wi-Fi networks in range (`--rescan no`), at most `WIFI_MAX`, saved profiles matched by SSID.
    fn wifi_list(&self) -> BResult<Vec<WifiNetwork>>;
    /// Runs the panel's line for a connected, saved or open network.
    fn wifi_enter(&self, e: &WifiEnterOwned) -> BResult<()>;
    /// One rescan, when the radio is on; the rescan's own refusal (too soon after the last) is not an error.
    fn rescan(&self) -> BResult<()>;
    /// Whether NetworkManager says the connection is behind a captive portal (`CONNECTIVITY` = `portal`).
    fn portal(&self) -> BResult<bool>;
    /// Starts the QR program of `share_argv`, detached: it takes the terminal's window on its own.
    fn share(&self, argv: &[String]) -> BResult<()>;
}

pub struct NmCli {
    exec: Arc<dyn Executor>,
}

impl NmCli {
    pub fn new(exec: Arc<dyn Executor>) -> Self {
        NmCli { exec }
    }
}

impl Network for NmCli {
    fn status(&self) -> BResult<NetStatus> {
        let wifi_enabled = parse_radio(&run_ok(&*self.exec, TOOL, &["-t", "radio", "wifi"])?)?;
        let active = parse_active(&run_ok(&*self.exec, TOOL, &["-t", "-f", "NAME,TYPE,DEVICE", "connection", "show", "--active"])?)?;
        Ok(NetStatus { wifi_enabled, active })
    }

    fn set_wifi(&self, on: bool) -> BResult<()> {
        run_ok(&*self.exec, TOOL, &["radio", "wifi", if on { "on" } else { "off" }]).map(|_| ())
    }

    fn vpn_profiles(&self) -> BResult<Vec<VpnProfile>> {
        parse_vpn(&run_ok(&*self.exec, TOOL, &["-t", "-f", "NAME,UUID,TYPE,ACTIVE", "connection", "show"])?)
    }

    fn vpn_set(&self, uuid: &str, up: bool) -> BResult<()> {
        if !valid_uuid(uuid) {
            return Err(unparsable(TOOL, "a profile uuid"));
        }
        run_argv(&*self.exec, &vpn_argv(uuid, up))
    }

    fn wifi_list(&self) -> BResult<Vec<WifiNetwork>> {
        let out = run_ok(&*self.exec, TOOL, &["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "no"])?;
        // The profiles are read only for a list that has networks, and one run each, bounded.
        let saved = if out.trim().is_empty() { Vec::new() } else { self.saved_profiles()? };
        wifi::parse_list(&out, &saved)
    }

    fn wifi_enter(&self, e: &WifiEnterOwned) -> BResult<()> {
        let uuid = match e {
            WifiEnterOwned::Disconnect { uuid } | WifiEnterOwned::Saved { uuid } => Some(uuid),
            WifiEnterOwned::Open { .. } => None,
        };
        if uuid.is_some_and(|u| !valid_uuid(u)) {
            return Err(unparsable(TOOL, "a profile uuid"));
        }
        run_argv(&*self.exec, &e.argv())
    }

    fn portal(&self) -> BResult<bool> {
        Ok(run_ok(&*self.exec, TOOL, &["-t", "-f", "CONNECTIVITY", "general"])?.trim() == "portal")
    }

    fn share(&self, argv: &[String]) -> BResult<()> {
        let Some((program, args)) = argv.split_first() else { return Err(unparsable(TOOL, "a share line")) };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        super::spawn_ok(&*self.exec, program, &args)
    }

    fn rescan(&self) -> BResult<()> {
        if parse_radio(&run_ok(&*self.exec, TOOL, &["-t", "radio", "wifi"])?)? {
            let _ = run_ok(&*self.exec, TOOL, &["device", "wifi", "rescan"]);
        }
        Ok(())
    }
}

impl NmCli {
    /// `(uuid, ssid)` of the saved Wi-Fi profiles, at most `SAVED_MAX`: the list of profiles, then the
    /// SSID of each. A profile whose SSID cannot be read is left out.
    fn saved_profiles(&self) -> BResult<Vec<(String, Vec<u8>)>> {
        let uuids = wifi::parse_wifi_profiles(&run_ok(&*self.exec, TOOL, &["-t", "-f", "UUID,TYPE", "connection", "show"])?)?;
        Ok(uuids
            .into_iter()
            .filter_map(|u| {
                let out = run_ok(&*self.exec, TOOL, &["-g", "802-11-wireless.ssid", "connection", "show", "uuid", &u]).ok()?;
                Some((u, wifi::parse_profile_ssid(&out)))
            })
            .collect())
    }
}

/// Runs a line built by `quick_argv` (the program first): the one way the panel's own lines run here.
fn run_argv(exec: &dyn Executor, argv: &[String]) -> BResult<()> {
    let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    run_ok(exec, &argv[0], &args).map(|_| ())
}

/// The VPN and WireGuard profiles of `connection show`: a profile with a uuid nmcli could not take
/// as one argument is dropped.
pub fn parse_vpn(out: &str) -> BResult<Vec<VpnProfile>> {
    let mut v = Vec::new();
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        let f = split_terse(line);
        // A line of another shape (a newline inside a name splits one record in two) is skipped.
        if f.len() != 4 {
            continue;
        }
        if !matches!(f[2].as_str(), "vpn" | "wireguard") || !valid_uuid(&f[1]) {
            continue;
        }
        v.push(VpnProfile { name: f[0].clone(), uuid: f[1].clone(), active: f[3] == "yes" });
    }
    v.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.cmp(&b.name)));
    v.truncate(VPN_MAX);
    Ok(v)
}

/// Fields separated by ":"; a field's ":" and "\" are escaped with "\".
pub fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    fields.last_mut().unwrap().push(n);
                }
            }
            ':' => fields.push(String::new()),
            c => fields.last_mut().unwrap().push(c),
        }
    }
    fields
}

pub fn parse_radio(out: &str) -> BResult<bool> {
    match out.trim() {
        "enabled" => Ok(true),
        "disabled" => Ok(false),
        other => Err(unparsable(TOOL, format!("radio state `{other}`"))),
    }
}

fn kind_label(t: &str) -> String {
    match t {
        "802-11-wireless" => "Wi-Fi",
        "802-3-ethernet" => "Ethernet",
        "wireguard" => "WireGuard",
        "vpn" => "VPN",
        "bluetooth" => "Bluetooth",
        other => other,
    }
    .to_string()
}

pub fn parse_active(out: &str) -> BResult<Vec<Connection>> {
    let mut v = Vec::new();
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        let f = split_terse(line);
        if f.len() != 3 {
            continue;
        }
        if f[1] == "loopback" {
            continue;
        }
        v.push(Connection { name: f[0].clone(), kind: kind_label(&f[1]), device: f[2].clone() });
    }
    Ok(v)
}

/// A NetworkManager uuid's longest, in bytes.
const UUID_MAX: usize = 64;

/// NetworkManager's uuid as a program will pass it to nmcli, one argument: hexadecimal digits and
/// dashes only, never a leading dash, at most 64 bytes.
pub fn valid_uuid(s: &str) -> bool {
    (1..=UUID_MAX).contains(&s.len()) && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;

    const ACTIVE: &str = include_str!("../../../tests/fixtures/nmcli-active.txt");

    #[test]
    fn splits_with_escapes() {
        assert_eq!(split_terse(r"a\:b:c\\d:e"), vec!["a:b", r"c\d", "e"]);
        assert_eq!(split_terse("alone"), vec!["alone"]);
    }

    #[test]
    fn real_active_connections_without_loopback() {
        let c = parse_active(ACTIVE).unwrap();
        assert_eq!(c.len(), 4);
        assert_eq!(c[0], Connection { name: "Wired connection 1".into(), kind: "Ethernet".into(), device: "enp0s0u1u2i10".into() });
        assert_eq!(c[1].kind, "Wi-Fi");
        assert_eq!(c[1].name, "MON_WIFI_1");
        assert_eq!(c[2].kind, "WireGuard");
    }

    #[test]
    fn badly_formatted_line() {
        assert!(parse_active("just:two\n").unwrap().is_empty(), "a malformed line is skipped, not the whole list");
        let c = parse_active("a\nb:wifi\nok:802-11-wireless:wlan0\n").unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].name, "ok");
    }

    #[test]
    fn radio() {
        assert_eq!(parse_radio("enabled\n"), Ok(true));
        assert_eq!(parse_radio("disabled\n"), Ok(false));
        assert!(parse_radio("activé\n").is_err());
    }

    #[test]
    fn exact_commands() {
        let f = Arc::new(FakeExecutor::new());
        f.ok("nmcli -t radio wifi", "enabled\n");
        f.ok("nmcli -t -f NAME,TYPE,DEVICE connection show --active", ACTIVE);
        f.ok("nmcli radio wifi off", "");
        let n = NmCli::new(f.clone());
        let st = n.status().unwrap();
        assert!(st.wifi_enabled);
        assert_eq!(st.active.len(), 4);
        n.set_wifi(false).unwrap();
    }

    const U1: &str = "11111111-2222-4333-8444-555555555555";
    const U2: &str = "11111111-2222-4333-8444-666666666666";

    #[test]
    fn vpn_profiles_are_parsed_bounded_and_ordered() {
        let out = format!(
            "work-vpn:{U1}:vpn:no\nWired connection 1:{U2}:802-3-ethernet:yes\nwg\\:home:{U2}:wireguard:yes\nbad:not a uuid:vpn:no\n"
        );
        let v = parse_vpn(&out).unwrap();
        assert_eq!(
            v,
            vec![
                VpnProfile { name: "wg:home".into(), uuid: U2.into(), active: true },
                VpnProfile { name: "work-vpn".into(), uuid: U1.into(), active: false },
            ],
            "the Ethernet profile and the one without a uuid are dropped, the active one first, `:` unescaped"
        );
        let many: String = (0..20).map(|i| format!("vpn-{i:02}:11111111-2222-4333-8444-5555555555{i:02}:vpn:no\n")).collect();
        let v = parse_vpn(&many).unwrap();
        assert_eq!(v.len(), VPN_MAX);
        assert_eq!(v[15].name, "vpn-15");
        assert!(parse_vpn("only:two\n").unwrap().is_empty());
        let v = parse_vpn("x\n:y\n\nwork:11111111-2222-4333-8444-555555555555:vpn:no\n").unwrap();
        assert_eq!(v.len(), 1, "the two halves of a name with a newline are skipped, the rest stays");
    }

    #[test]
    fn enter_brings_a_profile_up_or_down() {
        let f = Arc::new(FakeExecutor::new());
        f.ok("nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show", &format!("work-vpn:{U1}:vpn:no\n"));
        f.ok(&format!("nmcli connection up uuid {U1}"), "");
        f.ok(&format!("nmcli connection down uuid {U1}"), "");
        let n = NmCli::new(f.clone());
        assert_eq!(n.vpn_profiles().unwrap().len(), 1);
        n.vpn_set(U1, true).unwrap();
        n.vpn_set(U1, false).unwrap();
        assert!(n.vpn_set("-x", true).is_err(), "never a name that looks like an option");
        assert_eq!(
            f.calls(),
            [
                "nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show".to_string(),
                format!("nmcli connection up uuid {U1}"),
                format!("nmcli connection down uuid {U1}"),
            ]
        );
    }

    const LIST: &str = "\
 :home-5g:40:WPA2\n\
*:home-5g:72:WPA2\n\
 :cafe-guest:55:--\n\
 :cafe-guest:80:--\n\
 ::90:WPA2\n\
 :work-eap:60:WPA2 802.1X\n\
 :a\\:b\\\\c:30:WPA3\n\
 :-x:20:--\n";
    const PROFILES: &str = "11111111-2222-4333-8444-000000000001:802-3-ethernet\n11111111-2222-4333-8444-000000000002:802-11-wireless\n11111111-2222-4333-8444-000000000003:vpn\n";
    const LIST_LINE: &str = "nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan no";
    const UUID_HOME: &str = "11111111-2222-4333-8444-000000000002";

    fn wifi_fake() -> Arc<FakeExecutor> {
        let f = Arc::new(FakeExecutor::new());
        f.ok(LIST_LINE, LIST);
        f.ok("nmcli -t -f UUID,TYPE connection show", PROFILES);
        f.ok(&format!("nmcli -g 802-11-wireless.ssid connection show uuid {UUID_HOME}"), "home-5g\n");
        f
    }

    /// An SSID with a newline splits its row in two lines: neither half, nor an SSID with another
    /// control character, blanks the list.
    #[test]
    fn a_hostile_ssid_does_not_blank_the_wifi_list() {
        let f = Arc::new(FakeExecutor::new());
        f.ok(LIST_LINE, " :good:60:WPA2\n :x\ny:50:WPA2\n :tab\there:40:--\n :ok2:30:--\n");
        f.ok("nmcli -t -f UUID,TYPE connection show", "");
        let v = NmCli::new(f).wifi_list().unwrap();
        let names: Vec<&[u8]> = v.iter().map(|w| w.ssid.as_slice()).collect();
        assert_eq!(names, [b"good".as_slice(), b"ok2"]);
    }

    #[test]
    fn wifi_list_is_one_row_per_ssid_bounded_and_ordered() {
        let n = NmCli::new(wifi_fake());
        let v = n.wifi_list().unwrap();
        let names: Vec<String> = v.iter().map(|w| String::from_utf8(w.ssid.clone()).unwrap()).collect();
        // The connected, saved network first, then by signal; the hidden one (no SSID) is dropped.
        assert_eq!(names, ["home-5g", "cafe-guest", "work-eap", "a:b\\c", "-x"]);
        assert_eq!((v[0].signal, v[0].active, v[0].saved.as_deref()), (72, true, Some(UUID_HOME)), "the strongest of the two");
        assert_eq!((v[1].signal, v[1].security, v[1].saved.clone()), (80, WifiSecurity::Open, None));
        assert_eq!(v[2].security, WifiSecurity::Other, "802.1X is not a password network");
        assert_eq!(v[3].security, WifiSecurity::Psk);
        // 40 networks and 20 saved profiles: at most 32 networks, at most 16 profile reads.
        let many: String = (0..40).map(|i| format!(" :net-{i:02}:{}:WPA2\n", 10 + i)).collect();
        let profiles: String = (0..20).map(|i| format!("11111111-2222-4333-8444-0000000001{i:02}:802-11-wireless\n")).collect();
        let f = Arc::new(FakeExecutor::new());
        f.ok(LIST_LINE, &many);
        f.ok("nmcli -t -f UUID,TYPE connection show", &profiles);
        let v = NmCli::new(f.clone()).wifi_list().unwrap();
        assert_eq!(v.len(), WIFI_MAX);
        assert_eq!(f.calls().iter().filter(|c| c.starts_with("nmcli -g 802-11-wireless.ssid")).count(), SAVED_MAX);
    }

    #[test]
    fn an_escaped_ssid_reaches_nmcli_whole() {
        let f = wifi_fake();
        let n = NmCli::new(f.clone());
        let v = n.wifi_list().unwrap();
        let escaped = v.iter().find(|w| w.ssid == b"a:b\\c").expect("the terse escapes are undone");
        assert!(matches!(escaped.enter(), Enter::Ask(ref s) if s == "a:b\\c"));
        // An open network with such a name is one argv element.
        let open = WifiNetwork { ssid: b"a:b\\c".to_vec(), signal: 50, security: WifiSecurity::Open, saved: None, active: false };
        let Enter::Run(e) = open.enter() else { panic!("an open network runs") };
        f.ok("nmcli device wifi connect a:b\\c", "");
        n.wifi_enter(&e).unwrap();
        assert_eq!(e.argv(), ["nmcli", "device", "wifi", "connect", "a:b\\c"]);
        // A name that looks like an option is refused as the panel refuses it, and never split.
        let dash = v.iter().find(|w| w.ssid == b"-x").unwrap();
        assert!(matches!(dash.enter(), Enter::Unsupported));
        assert_eq!(WifiEnterOwned::Open { ssid: "-x".into() }.argv().last().map(String::as_str), Some("-x"));
        // Not UTF-8 (as bytes, or as the executor's lossy conversion leaves it): no action.
        for ssid in [vec![0x43, 0x61, 0x66, 0xE9], "caf\u{FFFD}".as_bytes().to_vec()] {
            let w = WifiNetwork { ssid, signal: 50, security: WifiSecurity::Open, saved: None, active: false };
            assert!(matches!(w.enter(), Enter::Unsupported));
        }
    }

    #[test]
    fn each_kind_of_network_has_the_panels_enter() {
        let mk = |security, saved: Option<&str>, active| WifiNetwork {
            ssid: b"home-5g".to_vec(),
            signal: 50,
            security,
            saved: saved.map(String::from),
            active,
        };
        let line = |n: WifiNetwork| match n.enter() {
            Enter::Run(e) => e.argv().join(" "),
            Enter::Ask(s) => format!("ask {s}"),
            Enter::Unsupported => "unsupported".into(),
            Enter::Nothing => "nothing".into(),
        };
        assert_eq!(line(mk(WifiSecurity::Psk, Some(U1), true)), format!("nmcli connection down uuid {U1}"));
        assert_eq!(line(mk(WifiSecurity::Psk, None, true)), "nothing");
        assert_eq!(line(mk(WifiSecurity::Psk, Some(U1), false)), format!("nmcli connection up uuid {U1}"));
        assert_eq!(line(mk(WifiSecurity::Open, None, false)), "nmcli device wifi connect home-5g");
        assert_eq!(line(mk(WifiSecurity::Psk, None, false)), "ask home-5g");
        assert_eq!(line(mk(WifiSecurity::Other, None, false)), "unsupported");
    }

    #[test]
    fn the_portal_state_is_read_from_the_connectivity() {
        let f = Arc::new(FakeExecutor::new());
        f.ok("nmcli -t -f CONNECTIVITY general", "portal\n");
        assert_eq!(NmCli::new(f.clone()).portal(), Ok(true));
        f.ok("nmcli -t -f CONNECTIVITY general", "full\n");
        assert_eq!(NmCli::new(f).portal(), Ok(false));
    }

    #[test]
    fn a_rescan_is_one_request_and_only_with_the_radio_on() {
        let f = Arc::new(FakeExecutor::new());
        f.ok("nmcli -t radio wifi", "disabled\n");
        NmCli::new(f.clone()).rescan().unwrap();
        assert_eq!(f.calls(), ["nmcli -t radio wifi"]);
        f.ok("nmcli -t radio wifi", "enabled\n");
        f.ok("nmcli device wifi rescan", "");
        NmCli::new(f.clone()).rescan().unwrap();
        assert_eq!(f.calls()[1..], ["nmcli -t radio wifi", "nmcli device wifi rescan"]);
        // The list itself never rescans.
        assert!(LIST_LINE.ends_with("--rescan no"));
    }

    #[test]
    fn uuids_are_checked_before_any_use() {
        assert!(valid_uuid("11111111-2222-4333-8444-555555555555"));
        for bad in ["", "-1111", "1111 2222", "1111;rm", "g111", &"a".repeat(65)] {
            assert!(!valid_uuid(bad), "{bad:?}");
        }
    }
}
