//! `Player`, one MPRIS player and what is known about it.

use crate::session::players::caps::Caps;
use crate::session::players::position_sync::PositionSync;
use crate::session::players::status::Status;
use crate::session::players::track::Track;
use alpheus_vocab::media::control::Control;

/// One MPRIS player and what is known about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// org.mpris.MediaPlayer2.spotify
    pub bus_name: String,
    /// :1.42
    pub unique: String,
    pub identity: Option<String>,
    pub status: Status,
    pub track: Track,
    pub caps: Caps,
    /// 1.0 by default; clamped to 0.0..=MAX_RATE.
    pub rate: f64,
    /// `Players::seq` at its last status change.
    pub changed: u64,
    /// How many times the status or the title changed: a later reading tells whether anyone touched
    /// the player since (`features/auto/headset/mod.rs`).
    pub touched: u32,
    /// The last position read (`Get Position`, `Seeked`); None after a status or track change until
    /// the popup resyncs it.
    pub position: Option<PositionSync>,
}

impl Player {
    pub(super) fn new(bus_name: String, unique: String) -> Player {
        Player {
            bus_name,
            unique,
            identity: None,
            status: Status::Stopped,
            track: Track::default(),
            caps: Caps::default(),
            rate: 1.0,
            changed: 0,
            touched: 0,
            position: None,
        }
    }

    /// Whether the player says it can do `c` now: PlayPause needs `CanPause` while
    /// playing and `CanPlay` otherwise; a capability it lacks makes the action a no-op.
    pub fn can(&self, c: Control) -> bool {
        match c {
            Control::PlayPause if self.status == Status::Playing => self.caps.pause,
            Control::PlayPause | Control::Play => self.caps.play,
            Control::Pause => self.caps.pause,
            Control::Next => self.caps.next,
            Control::Previous => self.caps.previous,
        }
    }
}
