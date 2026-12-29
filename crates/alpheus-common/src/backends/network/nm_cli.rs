//! `NmCli`, the network read and changed with `nmcli`, and the parsers of its terse outputs.

use crate::backends::error::unparsable;
use crate::backends::network::connection::Connection;
use crate::backends::network::status::NetStatus;
use crate::backends::network::vpn_profile::VpnProfile;
use crate::backends::network::wifi::enter_owned::WifiEnterOwned;
use crate::backends::network::wifi::{self, WifiNetwork};
use crate::backends::network::{Network, VPN_MAX, valid_uuid};
use crate::backends::result::{BResult, run_ok};
use crate::exec::executor::Executor;
use crate::radios::quick_argv::vpn_argv;
use std::sync::Arc;

pub(super) const TOOL: &str = "nmcli";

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
        Ok(wifi::parse_list(&out, &saved))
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
        crate::backends::result::spawn_ok(&*self.exec, program, &args)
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
    /// SSID of each. A profile whose SSID cannot be read is left out; when none can be read, the
    /// last failure is the answer, as an empty list would make a known network look new.
    fn saved_profiles(&self) -> BResult<Vec<(String, Vec<u8>)>> {
        let uuids = wifi::parse_wifi_profiles(&run_ok(&*self.exec, TOOL, &["-t", "-f", "UUID,TYPE", "connection", "show"])?)?;
        let (mut saved, mut failed) = (Vec::new(), None);
        for u in uuids {
            match run_ok(&*self.exec, TOOL, &["-g", "802-11-wireless.ssid", "connection", "show", "uuid", &u]) {
                Ok(out) => saved.push((u, wifi::parse_profile_ssid(&out))),
                Err(e) => failed = Some(e),
            }
        }
        match failed {
            Some(e) if saved.is_empty() => Err(e),
            _ => Ok(saved),
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;

    const PROFILES: &str = "11111111-2222-4333-8444-000000000001:802-11-wireless\n11111111-2222-4333-8444-000000000002:802-11-wireless\n";
    const SECOND: &str = "nmcli -g 802-11-wireless.ssid connection show uuid 11111111-2222-4333-8444-000000000002";

    fn fake() -> Arc<FakeExecutor> {
        let f = Arc::new(FakeExecutor::new());
        f.ok("nmcli -t -f UUID,TYPE connection show", PROFILES);
        f
    }

    #[test]
    fn saved_profiles_none_of_which_can_be_read_are_an_error() {
        assert!(NmCli::new(fake()).saved_profiles().is_err(), "a known network would look new");
    }

    #[test]
    fn one_unreadable_profile_is_left_out() {
        let f = fake();
        f.ok(SECOND, "home-5g\n");
        let saved = NmCli::new(f).saved_profiles().unwrap();
        assert_eq!(saved, [("11111111-2222-4333-8444-000000000002".to_string(), b"home-5g".to_vec())]);
    }

    #[test]
    fn no_saved_wifi_profile_is_no_error() {
        let f = Arc::new(FakeExecutor::new());
        f.ok("nmcli -t -f UUID,TYPE connection show", "");
        assert_eq!(NmCli::new(f).saved_profiles(), Ok(Vec::new()));
    }
}
