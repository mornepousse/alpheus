//! The Wi-Fi list of the control center: `nmcli device wifi list` as a bounded, ordered list, the
//! saved profiles matched by SSID, and the commands Enter runs (the panel's lines, `quick_argv`).
//!
//! Never:
//! - rescan on a read: `--rescan no`, the rescan is one explicit request (`Network::rescan`);
//! - put an SSID or a profile uuid in an error: a failure names the tool, as everywhere here;
//! - build a command line the panel does not (`quick_argv::wifi_enter_argv`).
//!
//! See: docs/features/control-center.md (Network).

pub mod enter;
pub mod enter_owned;
pub mod security;

use crate::backends::error::unparsable;
use crate::backends::network::nm_cli::{TOOL, split_terse};
use crate::backends::network::valid_uuid;
use crate::backends::network::wifi_enter::EnterView;
use crate::backends::network::wifi_enter::kind::{EnterKind, enter_kind};
use crate::backends::result::BResult;
use enter::Enter;
use enter_owned::WifiEnterOwned;
use security::WifiSecurity;

/// The networks listed, at most.
pub const WIFI_MAX: usize = 32;

/// The saved Wi-Fi profiles read (one `nmcli` run each), at most.
pub const SAVED_MAX: usize = 16;

/// One network of the list: the strongest access point of its SSID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNetwork {
    /// The name as bytes: never trimmed, never lossy-converted for use as an argument.
    pub ssid: Vec<u8>,
    pub signal: u8,
    pub security: WifiSecurity,
    /// The uuid of the saved profile of this SSID.
    pub saved: Option<String>,
    /// The network the radio is connected to.
    pub active: bool,
}

impl WifiNetwork {
    pub fn secured(&self) -> bool {
        self.security != WifiSecurity::Open
    }
}

impl WifiNetwork {
    pub fn enter(&self) -> Enter {
        // The lossy conversion of the executor leaves U+FFFD where nmcli's own conversion changed bytes.
        let ssid = std::str::from_utf8(&self.ssid).ok();
        let lossy = ssid.is_none_or(|s| s.contains(char::REPLACEMENT_CHARACTER));
        let view = EnterView::new(self.active, self.saved.is_some(), &self.ssid, self.security).lossy(lossy);
        match (enter_kind(&view), &self.saved, ssid) {
            (EnterKind::Connected, Some(uuid), _) => Enter::Run(WifiEnterOwned::Disconnect { uuid: uuid.clone() }),
            (EnterKind::Connected, None, _) => Enter::Nothing,
            (EnterKind::Saved, Some(uuid), _) => Enter::Run(WifiEnterOwned::Saved { uuid: uuid.clone() }),
            (EnterKind::Open, _, Some(ssid)) => Enter::Run(WifiEnterOwned::Open { ssid: ssid.to_string() }),
            (EnterKind::Secured, _, Some(ssid)) => Enter::Ask(ssid.to_string()),
            _ => Enter::Unsupported,
        }
    }
}

fn security_of(field: &str) -> WifiSecurity {
    if field.is_empty() || field == "--" {
        WifiSecurity::Open
    } else if field.contains("802.1X") || !field.contains("WPA") {
        WifiSecurity::Other
    } else {
        WifiSecurity::Psk
    }
}

/// `IN-USE,SSID,SIGNAL,SECURITY`: one network per SSID at its strongest signal, hidden SSIDs
/// dropped, ordered as the panel: connected, saved, then by signal (then by name), at most `WIFI_MAX`.
/// `saved` is `(uuid, ssid)` of each saved profile.
pub(super) fn parse_list(out: &str, saved: &[(String, Vec<u8>)]) -> BResult<Vec<WifiNetwork>> {
    let mut v: Vec<WifiNetwork> = Vec::new();
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        let f = split_terse(line);
        // A line of another shape is the half of an SSID that holds a newline: skipped, with its
        // other half, so one hostile access point cannot blank the list. An SSID with any control
        // character is dropped too.
        if f.len() != 4 || f[1].chars().any(char::is_control) {
            continue;
        }
        if f[1].is_empty() {
            continue;
        }
        let signal = f[2].trim().parse::<u8>().unwrap_or(0).min(100);
        let active = f[0].trim() == "*";
        let ssid = f[1].clone().into_bytes();
        match v.iter_mut().find(|n| n.ssid == ssid) {
            Some(n) => {
                n.active |= active;
                if signal > n.signal {
                    n.signal = signal;
                    n.security = security_of(&f[3]);
                }
            }
            None => {
                let saved = saved.iter().find(|(_, s)| *s == ssid).map(|(u, _)| u.clone());
                v.push(WifiNetwork { ssid, signal, security: security_of(&f[3]), saved, active });
            }
        }
    }
    v.sort_by(|a, b| {
        (!a.active, a.saved.is_none(), std::cmp::Reverse(a.signal), &a.ssid).cmp(&(
            !b.active,
            b.saved.is_none(),
            std::cmp::Reverse(b.signal),
            &b.ssid,
        ))
    });
    v.truncate(WIFI_MAX);
    Ok(v)
}

/// The uuids of the Wi-Fi profiles in `UUID,TYPE` lines, at most `SAVED_MAX`.
pub(super) fn parse_wifi_profiles(out: &str) -> BResult<Vec<String>> {
    let mut v = Vec::new();
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        let f = split_terse(line);
        if f.len() != 2 {
            return Err(unparsable(TOOL, format!("{} fields instead of 2", f.len())));
        }
        if f[1] == "802-11-wireless" && valid_uuid(&f[0]) && v.len() < SAVED_MAX {
            v.push(f[0].clone());
        }
    }
    Ok(v)
}

/// A profile's SSID from `nmcli -g 802-11-wireless.ssid`: one line, escapes undone.
pub(super) fn parse_profile_ssid(out: &str) -> Vec<u8> {
    split_terse(out.trim_end_matches('\n')).join(":").into_bytes()
}
