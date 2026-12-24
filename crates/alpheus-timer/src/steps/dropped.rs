//! `Dropped`, why a shutdown on file is not kept.

/// Why a shutdown on file is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    /// Saved by an earlier boot (the state directory outlives a reboot), or of an unknown age.
    BeforeBoot,
    /// `[quick] poweroff` is empty: there is nothing to run at the end.
    NoPoweroff,
}

impl Dropped {
    /// The log line, a fixed word.
    pub fn line(self) -> &'static str {
        match self {
            Dropped::BeforeBoot => "timer: shutdown from before this boot, dropped",
            Dropped::NoPoweroff => "timer: shutdown dropped (no poweroff command)",
        }
    }
}
