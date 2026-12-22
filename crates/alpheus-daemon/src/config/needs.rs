//! The sources a module asks for, as plain flags.

/// The sources a module asks for (`startup::wanted`): a module that is not in `modules` costs
/// nothing. Plain bit flags, combined with `|` in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Needs(u16);

impl Needs {
    pub(crate) const NONE: Needs = Needs(0);
    /// The pw-dump child.
    pub(crate) const SOUND: Needs = Needs(1);
    /// The D-Bus domains (one flag each).
    pub(crate) const NETWORK: Needs = Needs(1 << 1);
    pub(crate) const BLUETOOTH: Needs = Needs(1 << 2);
    pub(crate) const BATTERY: Needs = Needs(1 << 3);
    pub(crate) const POWER_PROFILE: Needs = Needs(1 << 4);
    pub(crate) const RESOURCES: Needs = Needs(1 << 5);
    /// The tray's session-bus connection.
    pub(crate) const TRAY: Needs = Needs(1 << 6);
    pub(crate) const MEDIA: Needs = Needs(1 << 7);
    pub(crate) const NOTIFICATIONS: Needs = Needs(1 << 8);
    /// The camera devices' inotify watch and scan.
    pub(crate) const CAMERA: Needs = Needs(1 << 9);
    /// The sound source publishes for the OSD too (a microphone or a label change), not the sink's
    /// volume alone.
    pub(crate) const OSD_SCOPE: Needs = Needs(1 << 10);
    /// systemd's failed-units count (the D-Bus `Units` domain): the `failed` module.
    pub(crate) const UNITS: Needs = Needs(1 << 11);
    /// The compositor source's keyboard layout and mode (`startup::keyboard_wanted`).
    pub(crate) const KEYBOARD: Needs = Needs(1 << 12);

    pub(crate) const fn or(self, other: Needs) -> Needs {
        Needs(self.0 | other.0)
    }

    pub(crate) const fn contains(self, other: Needs) -> bool {
        self.0 & other.0 == other.0
    }
}
