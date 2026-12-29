//! `Kind`, the radio types airplane mode switches.

/// The radio types airplane mode switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Wlan,
    Bluetooth,
    Wwan,
}

impl Kind {
    /// From the `type` file's word; None for any other type (`gps`, `nfc`, `uwb`, `fm`).
    pub(super) fn of(word: &str) -> Option<Kind> {
        match word {
            "wlan" => Some(Kind::Wlan),
            "bluetooth" => Some(Kind::Bluetooth),
            "wwan" => Some(Kind::Wwan),
            _ => None,
        }
    }
}
