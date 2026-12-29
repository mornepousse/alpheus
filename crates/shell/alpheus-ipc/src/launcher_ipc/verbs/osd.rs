//! `OsdVerb`, `--osd`'s word.

/// `--osd`'s word: what the on-screen display reads, then shows. Volume and the
/// microphone have none: the bar follows them on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdVerb {
    Brightness,
}

impl OsdVerb {
    pub const ALL: [OsdVerb; 1] = [OsdVerb::Brightness];

    pub fn word(self) -> &'static str {
        match self {
            OsdVerb::Brightness => "brightness",
        }
    }

    pub fn parse(s: &str) -> Option<OsdVerb> {
        OsdVerb::ALL.into_iter().find(|v| v.word() == s)
    }
}
