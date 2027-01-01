//! `BarVerb`, `--bar`'s verb: hiding, showing or toggling the bar surfaces.

/// `--bar`'s word: hide or show every bar surface on demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarVerb {
    /// Hide the bar when shown, or show it again when hidden.
    Toggle,
    /// Show the bar on every known output (no-op when already shown).
    Show,
    /// Hide every bar surface and release its exclusive zone (no-op when already hidden).
    Hide,
}

impl BarVerb {
    pub const ALL: [BarVerb; 3] = [BarVerb::Toggle, BarVerb::Show, BarVerb::Hide];

    pub fn word(self) -> &'static str {
        match self {
            BarVerb::Toggle => "toggle",
            BarVerb::Show => "show",
            BarVerb::Hide => "hide",
        }
    }

    pub fn parse(s: &str) -> Option<BarVerb> {
        BarVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}
