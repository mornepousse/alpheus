//! `NightSet`, `night-light`'s word.

/// `night-light`'s word: the switch of the control center's Displays tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightSet {
    Auto,
    On,
    Off,
}

impl NightSet {
    pub const ALL: [NightSet; 3] = [NightSet::Auto, NightSet::On, NightSet::Off];

    pub fn word(self) -> &'static str {
        match self {
            NightSet::Auto => "auto",
            NightSet::On => "on",
            NightSet::Off => "off",
        }
    }

    pub fn parse(s: &str) -> Option<NightSet> {
        NightSet::ALL.into_iter().find(|v| v.word() == s)
    }
}
