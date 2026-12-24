//! `ShieldVerb`, `--shield`'s verb.

/// `--shield`'s word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldVerb {
    On,
    Off,
    Toggle,
    /// Prints the state, and the blocked USB devices while on.
    Status,
    /// Opens the picker of the blocked USB devices in the launcher's box.
    Allow,
}

impl ShieldVerb {
    pub const ALL: [ShieldVerb; 5] = [ShieldVerb::On, ShieldVerb::Off, ShieldVerb::Toggle, ShieldVerb::Status, ShieldVerb::Allow];

    pub fn word(self) -> &'static str {
        match self {
            ShieldVerb::On => "on",
            ShieldVerb::Off => "off",
            ShieldVerb::Toggle => "toggle",
            ShieldVerb::Status => "status",
            ShieldVerb::Allow => "allow",
        }
    }

    pub fn parse(s: &str) -> Option<ShieldVerb> {
        ShieldVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}
