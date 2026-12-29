//! `Status`, what a player is doing.

/// What a player is doing. `Stopped` hides the player from the bar and the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing,
    Paused,
    Stopped,
}

impl Status {
    /// MPRIS `PlaybackStatus`: "Playing" and "Paused"; anything else ("Stopped", an unknown word, a
    /// wrong case) is Stopped, which hides the player.
    pub fn parse(s: &str) -> Status {
        match s {
            "Playing" => Status::Playing,
            "Paused" => Status::Paused,
            _ => Status::Stopped,
        }
    }

    /// The active player's score: playing 2, paused 1, stopped never shown.
    pub(super) fn score(self) -> u8 {
        match self {
            Status::Playing => 2,
            Status::Paused => 1,
            Status::Stopped => 0,
        }
    }
}
