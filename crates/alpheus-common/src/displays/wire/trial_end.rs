//! `TrialEnd`, how a trial of a displays change ended.

/// How a trial ended, for the TUI's Keep box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialEnd {
    Kept,
    Reverted,
    ScreenLost,
    ChangedElsewhere,
    Refused,
    NoAnswer,
}

impl TrialEnd {
    pub(in crate::displays) const ALL: [TrialEnd; 6] =
        [TrialEnd::Kept, TrialEnd::Reverted, TrialEnd::ScreenLost, TrialEnd::ChangedElsewhere, TrialEnd::Refused, TrialEnd::NoAnswer];

    pub(super) fn word(self) -> &'static str {
        match self {
            TrialEnd::Kept => "kept",
            TrialEnd::Reverted => "reverted",
            TrialEnd::ScreenLost => "screen-lost",
            TrialEnd::ChangedElsewhere => "changed-elsewhere",
            TrialEnd::Refused => "refused",
            TrialEnd::NoAnswer => "no-answer",
        }
    }
}
