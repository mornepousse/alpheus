//! `Phase`, a part of a Pomodoro: a work session, a short break or the long break.

/// The parts of a Pomodoro: a work session, a short break, and the long break that closes a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Work,
    ShortBreak,
    LongBreak,
}

impl Phase {
    /// The word the state file keeps for this phase.
    pub fn word(self) -> &'static str {
        match self {
            Phase::Work => "work",
            Phase::ShortBreak => "short",
            Phase::LongBreak => "long",
        }
    }

    /// The phase a state-file word names; None for any other word. It tries each phase's own
    /// `word()`, so the two functions cannot disagree.
    pub(super) fn of_word(w: &str) -> Option<Phase> {
        [Phase::Work, Phase::ShortBreak, Phase::LongBreak].into_iter().find(|p| p.word() == w)
    }
}
