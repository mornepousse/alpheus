//! `DndVerb`, `--dnd`'s word.

/// `--dnd`'s word: the bar's do-not-disturb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndVerb {
    On,
    Off,
    Toggle,
}

impl DndVerb {
    pub const ALL: [DndVerb; 3] = [DndVerb::On, DndVerb::Off, DndVerb::Toggle];

    pub fn word(self) -> &'static str {
        match self {
            DndVerb::On => "on",
            DndVerb::Off => "off",
            DndVerb::Toggle => "toggle",
        }
    }

    pub fn parse(s: &str) -> Option<DndVerb> {
        DndVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}
