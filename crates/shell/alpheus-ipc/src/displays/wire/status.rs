//! `Status`, what the daemon can say of its displays.

/// What the daemon says of its displays module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The compositor's output manager is bound and the heads are read.
    Ready,
    /// `[displays]` is off in `bar.toml`.
    Off,
    /// The compositor offers no output management.
    NoManager,
}

impl Status {
    pub(in crate::displays) const ALL: [Status; 3] = [Status::Ready, Status::Off, Status::NoManager];

    pub(super) fn word(self) -> &'static str {
        match self {
            Status::Ready => "ready",
            Status::Off => "off",
            Status::NoManager => "no-manager",
        }
    }
}
