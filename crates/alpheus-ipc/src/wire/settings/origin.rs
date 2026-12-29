//! `Origin`, where a settings row's value comes from, and its word on the wire.

/// Where a row's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Set from the control center.
    Saved,
    /// The user's own file (`bar.toml`, `launcher.toml`, `theme.toml`).
    File,
    Default,
    /// Saved, but not applied: it no longer passes the checks.
    Stale,
}

impl Origin {
    pub(super) fn word(self) -> &'static str {
        match self {
            Origin::Saved => "saved",
            Origin::File => "file",
            Origin::Default => "default",
            Origin::Stale => "stale",
        }
    }

    pub(super) fn parse(s: &str) -> Option<Origin> {
        [Origin::Saved, Origin::File, Origin::Default, Origin::Stale].into_iter().find(|o| o.word() == s)
    }
}
