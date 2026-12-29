//! `Security`, an access point's security, from NetworkManager's flags.

const AP_PRIVACY: u32 = 0x1;
const KEY_MGMT_PSK: u32 = 0x100;
const KEY_MGMT_802_1X: u32 = 0x200;
const KEY_MGMT_SAE: u32 = 0x400;
const KEY_MGMT_OWE: u32 = 0x800;
const KEY_MGMT_OWE_TM: u32 = 0x1000;
const KEY_MGMT_EAP_SUITE_B_192: u32 = 0x2000;

/// An access point's security, from NetworkManager's NM80211ApFlags and NM80211ApSecurityFlags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// No key: open, or OWE (opportunistic encryption, no password).
    Open,
    /// WPA or WPA2 personal, WPA3 SAE: a password.
    Psk,
    /// 802.1X (enterprise): left to `More…`.
    Enterprise,
    /// WEP, or anything else secured: left to `More…`.
    Other,
}

impl Security {
    /// `flags`: the access point's Flags; `wpa`, `rsn`: its WpaFlags and RsnFlags. 802.1X first: a
    /// network offering it beside a password is still one the panel cannot join with a password only.
    pub fn from_flags(flags: u32, wpa: u32, rsn: u32) -> Security {
        let keys = wpa | rsn;
        if keys & (KEY_MGMT_802_1X | KEY_MGMT_EAP_SUITE_B_192) != 0 {
            Security::Enterprise
        } else if keys & (KEY_MGMT_PSK | KEY_MGMT_SAE) != 0 {
            Security::Psk
        } else if keys & (KEY_MGMT_OWE | KEY_MGMT_OWE_TM) != 0 {
            Security::Open
        } else if flags & AP_PRIVACY != 0 {
            Security::Other
        } else {
            Security::Open
        }
    }

    /// The detail's lock mark.
    pub fn secured(self) -> bool {
        self != Security::Open
    }
}
