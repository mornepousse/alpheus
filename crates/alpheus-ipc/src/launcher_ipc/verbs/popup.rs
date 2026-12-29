//! `PopupVerb`, `--popup`'s verb.

/// `--popup`'s word: the bar module whose left click opens a popup from a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupVerb {
    Media,
    Privacy,
    Shield,
    Volume,
    Network,
    Bluetooth,
    Battery,
    Resources,
    Notifications,
    Timer,
    Clock,
    Power,
}

impl PopupVerb {
    pub const ALL: [PopupVerb; 12] = [
        PopupVerb::Media,
        PopupVerb::Privacy,
        PopupVerb::Shield,
        PopupVerb::Volume,
        PopupVerb::Network,
        PopupVerb::Bluetooth,
        PopupVerb::Battery,
        PopupVerb::Resources,
        PopupVerb::Notifications,
        PopupVerb::Timer,
        PopupVerb::Clock,
        PopupVerb::Power,
    ];

    /// The module's own name in `modules`.
    pub fn word(self) -> &'static str {
        match self {
            PopupVerb::Media => "media",
            PopupVerb::Privacy => "privacy",
            PopupVerb::Shield => "shield",
            PopupVerb::Volume => "volume",
            PopupVerb::Network => "network",
            PopupVerb::Bluetooth => "bluetooth",
            PopupVerb::Battery => "battery",
            PopupVerb::Resources => "resources",
            PopupVerb::Notifications => "notifications",
            PopupVerb::Timer => "timer",
            PopupVerb::Clock => "clock",
            PopupVerb::Power => "power",
        }
    }

    pub fn parse(s: &str) -> Option<PopupVerb> {
        PopupVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}
