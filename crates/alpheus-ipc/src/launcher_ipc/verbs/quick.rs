//! `QuickVerb`, `--quick`'s verb.

/// `--quick`'s optional word: where the panel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickVerb {
    /// `--quick`: the first row.
    Top,
    /// `--quick sound`: the volume row.
    Sound,
    /// `--quick wifi`: the Wi-Fi detail, open at once.
    Wifi,
    /// `--quick bluetooth`: the Bluetooth detail.
    Bluetooth,
    /// `--quick vpn`: the VPN detail, open at once.
    Vpn,
    /// `--quick shield`: the Shield detail.
    Shield,
    /// `--quick dnd`: the do-not-disturb detail.
    Dnd,
    /// `--quick battery`: the Battery row, no detail.
    Battery,
}

impl QuickVerb {
    pub const ALL: [QuickVerb; 8] = [
        QuickVerb::Top,
        QuickVerb::Sound,
        QuickVerb::Wifi,
        QuickVerb::Bluetooth,
        QuickVerb::Vpn,
        QuickVerb::Shield,
        QuickVerb::Dnd,
        QuickVerb::Battery,
    ];

    /// The word after `quick` (wire) and `--quick` (command line); None for the top.
    pub fn word(self) -> Option<&'static str> {
        match self {
            QuickVerb::Top => None,
            QuickVerb::Sound => Some("sound"),
            QuickVerb::Wifi => Some("wifi"),
            QuickVerb::Bluetooth => Some("bluetooth"),
            QuickVerb::Vpn => Some("vpn"),
            QuickVerb::Shield => Some("shield"),
            QuickVerb::Dnd => Some("dnd"),
            QuickVerb::Battery => Some("battery"),
        }
    }

    /// A word after `quick`: "sound", "wifi", "bluetooth", "vpn", "shield", "dnd" or "battery".
    pub fn parse(s: &str) -> Option<QuickVerb> {
        QuickVerb::ALL.into_iter().find(|v| v.word() == Some(s))
    }
}
