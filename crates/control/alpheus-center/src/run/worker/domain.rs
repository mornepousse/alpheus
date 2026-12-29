//! `Domain`, one thing the worker reads, and the tabs that show it.

/// A group of values the worker reads together. A tab lists the domains it shows (`TabSpec::domains`)
/// and only those are read while it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Domain {
    Volume,
    Brightness,
    Dnd,
    KeepAwake,
    /// The keyboard's backlight (Home), read only when `[quick] kbd_backlight` allows it.
    KbdBacklight,
    /// `[quick] night_light`'s state (Home), read only with a `toggle` configured.
    NightQuick,
    Profiles,
    Network,
    Bluetooth,
    Audio,
    Displays,
    /// The daemon's last battery reading and its charge limit (the Power tab).
    Battery,
    /// The daemon's Shield state and blocked devices.
    Shield,
    /// The daemon's night light state, for the Displays tab.
    NightAuto,
    /// The paired Bluetooth devices.
    Paired,
    /// The airplane mode's switch (Network).
    Airplane,
    /// The saved VPN profiles (Network).
    Vpn,
    /// The Wi-Fi list (Network): read when the tab is shown and after an action, never on its period.
    Wifi,
    /// The Settings tab's rows (`settings`), read when shown and after a change.
    Settings,
    /// The failed units of both managers.
    Failed,
    /// The session health checks that are cheap enough to repeat.
    Health,
}

impl Domain {
    /// Whether the tab's period reads it again: the Wi-Fi list (one `nmcli` run, and one per saved
    /// profile) and Shield (the daemon's `blocked` command) are read on entering the tab, after an
    /// action and on F5 only.
    pub fn on_period(self) -> bool {
        !matches!(self, Domain::Wifi | Domain::Shield)
    }

    /// Every domain.
    pub const ALL: [Domain; 21] = [
        Domain::Volume,
        Domain::Brightness,
        Domain::Dnd,
        Domain::KeepAwake,
        Domain::KbdBacklight,
        Domain::NightQuick,
        Domain::Profiles,
        Domain::Network,
        Domain::Bluetooth,
        Domain::Audio,
        Domain::Displays,
        Domain::Battery,
        Domain::Shield,
        Domain::NightAuto,
        Domain::Paired,
        Domain::Airplane,
        Domain::Vpn,
        Domain::Wifi,
        Domain::Settings,
        Domain::Failed,
        Domain::Health,
    ];
}
