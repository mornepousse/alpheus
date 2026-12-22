//! The MPRIS players the bus follows, as the wire tells them: status, track, capabilities, rate,
//! position, the one the user pinned. Bounded (at most 16 players, strings cleaned and cut), pure
//! (the caller passes `now`), and free of any view: what the bar and the popup show of it is the
//! media feature's.
//!
//! Never: name D-Bus (`session_bus/codec` turns what a player sends into `Value`), read the clock,
//! start a thread or a process, or write anything to a player.
//!
//! See: docs/features/media.md, docs/decisions.md ("The active media player is the pinned one, else
//! the best status", "One connection owning two MPRIS names keeps the first").

pub mod track;

use crate::session_bus::codec::Value;
use alpheus_vocab::vocab::Control;
use std::time::Instant;
pub use track::{MAX_ARTISTS, MAX_RATE, Track};
use track::{clean_text, rate};

/// Every MPRIS player's well-known name starts with this.
pub const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
/// Players tracked at most: a 17th is refused.
pub const MAX_PLAYERS: usize = 16;
/// playerctld's own name after the prefix: a proxy that mirrors another player, always ignored.
const PLAYERCTLD: &str = "playerctld";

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
    fn score(self) -> u8 {
        match self {
            Status::Playing => 2,
            Status::Paused => 1,
            Status::Stopped => 0,
        }
    }
}


/// What a player says it can do now (MPRIS `CanPlay`, `CanPause`, `CanGoNext`, `CanGoPrevious`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Caps {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
}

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
    fn new(bus_name: String, unique: String) -> Player {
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

/// A position read from a player at `at`: the popup counts on from it (`position_now`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionSync {
    pub at: Instant,
    pub us: u64,
}

/// What a change asks the D-Bus side to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    None,
    /// `Metadata` came invalidated (its name only): re-read it with one `Get` from this unique name.
    Metadata(String),
}

/// What `Players::apply` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub need: Need,
    /// Something the bar or the popup shows moved: the status, the track or a capability. Never for
    /// Rate, Volume or a value repeated (the view is rebuilt only then).
    pub visible: bool,
}

/// The players known, in discovery order (the popup's order).
#[derive(Debug, Default)]
pub struct Players {
    list: Vec<Player>,
    /// A bus name chosen in the popup: active while it exists and is not Stopped.
    pinned: Option<String>,
    /// Counts status changes, so a tie goes to the latest.
    seq: u64,
}

impl Players {
    /// Never queried: playerctld always (`playerctld`, or `playerctld.` followed by
    /// anything; `playerctldx` is another player), then any player whose bus name contains one of
    /// `ignore`'s substrings (an empty one matches nothing).
    pub fn is_ignored(bus_name: &str, ignore: &[String]) -> bool {
        // The name without `org.mpris.MediaPlayer2.`; a name without the prefix is taken whole.
        let own = match bus_name.strip_prefix(MPRIS_PREFIX) {
            Some(rest) => rest,
            None => bus_name,
        };
        if own == PLAYERCTLD {
            return true;
        }
        if let Some(rest) = own.strip_prefix(PLAYERCTLD)
            && rest.starts_with('.')
        {
            return true;
        }
        for substring in ignore {
            if !substring.is_empty() && bus_name.contains(substring.as_str()) {
                return true;
            }
        }
        false
    }

    /// A new player, Stopped until its properties arrive; false when MAX_PLAYERS are already
    /// tracked, or when that bus name or that unique name already is (one connection owning two
    /// MPRIS names keeps the first: signals carry only the unique name). See docs/decisions.md,
    /// "One connection owning two MPRIS names keeps the first".
    pub fn add(&mut self, bus_name: String, unique: String) -> bool {
        if self.list.len() >= MAX_PLAYERS {
            return false;
        }
        for known in &self.list {
            if known.bus_name == bus_name || known.unique == unique {
                return false;
            }
        }
        self.list.push(Player::new(bus_name, unique));
        true
    }

    /// Forgets the player of `unique`, and its pin; false when none had it.
    pub fn remove_unique(&mut self, unique: &str) -> bool {
        let Some(i) = self.list.iter().position(|p| p.unique == unique) else { return false };
        let gone = self.list.remove(i);
        // `as_deref` reads the pinned `Option<String>` as an `Option<&str>`, to compare it with a
        // `&str` without copying the name.
        if self.pinned.as_deref() == Some(gone.bus_name.as_str()) {
            self.pinned = None;
        }
        true
    }

    /// Its `Identity`, cleaned; a blank one is none.
    pub fn set_identity(&mut self, unique: &str, identity: &str) {
        if let Some(p) = self.list.iter_mut().find(|p| p.unique == unique) {
            p.identity = clean_text(identity);
        }
    }

    /// The Player interface's properties (`GetAll`, `PropertiesChanged`): `PlaybackStatus`,
    /// `Metadata`, `Rate`, `CanPlay`, `CanPause`, `CanGoNext`, `CanGoPrevious`; anything else, or a
    /// value of another type, is ignored (`Position` included: it comes from `set_position`). A
    /// status, track or rate change forgets the position. Need::Metadata when `Metadata` is
    /// invalidated.
    pub fn apply(&mut self, unique: &str, changed: &[(String, Value)], invalidated: &[String]) -> Applied {
        // Taking the two fields out of `self` at once lets the borrow checker see that the player
        // (borrowed from `list`) and the counter `seq` are different things, so both can change.
        let Players { list, seq, .. } = self;
        let Some(p) = list.iter_mut().find(|p| p.unique == unique) else { return Applied { need: Need::None, visible: false } };
        // What was shown before the change, to say afterwards whether the status or an ability moved.
        let (status, caps) = (p.status, p.caps);
        let mut visible = false;
        for (key, value) in changed {
            match (key.as_str(), value) {
                ("PlaybackStatus", Value::Str(s)) => {
                    let status = Status::parse(s);
                    if status != p.status {
                        *seq += 1;
                        p.changed = *seq;
                        p.status = status;
                        p.touched = p.touched.wrapping_add(1);
                        p.position = None;
                    }
                }
                ("Metadata", Value::Map(entries)) => {
                    let track = Track::from_metadata(entries);
                    if track != p.track {
                        if track.title != p.track.title {
                            p.touched = p.touched.wrapping_add(1);
                        }
                        p.track = track;
                        p.position = None;
                        visible = true;
                    }
                }
                ("Rate", v) => {
                    // A rate that is not a number, or is the one already known, changes nothing.
                    if let Some(r) = rate(v)
                        && r != p.rate
                    {
                        p.rate = r;
                        p.position = None;
                    }
                }
                ("CanPlay", Value::Bool(b)) => p.caps.play = *b,
                ("CanPause", Value::Bool(b)) => p.caps.pause = *b,
                ("CanGoNext", Value::Bool(b)) => p.caps.next = *b,
                ("CanGoPrevious", Value::Bool(b)) => p.caps.previous = *b,
                _ => {}
            }
        }
        let visible = visible || p.status != status || p.caps != caps;
        // An invalidated `Metadata` comes as its name only: its value has to be asked for again.
        let need = if invalidated.iter().any(|k| k == "Metadata") { Need::Metadata(unique.to_string()) } else { Need::None };
        Applied { need, visible }
    }

    /// Records the position just read from the player of `unique`.
    pub fn set_position(&mut self, unique: &str, sync: PositionSync) {
        if let Some(p) = self.list.iter_mut().find(|p| p.unique == unique) {
            p.position = Some(sync);
        }
    }

    /// Pins the player of `bus_name` (chosen in the popup); an unknown name changes nothing.
    pub fn pin(&mut self, bus_name: &str) {
        if self.list.iter().any(|p| p.bus_name == bus_name) {
            self.pinned = Some(bus_name.to_string());
        }
    }

    /// The pinned player while it is not Stopped; otherwise the best score, a tie going to the
    /// latest status change. None when every player is Stopped. See docs/decisions.md, "The active
    /// media player is the pinned one, else the best status".
    pub fn active(&self) -> Option<&Player> {
        if let Some(pinned) = self.pinned.as_deref()
            && let Some(player) = self.shown().find(|p| p.bus_name == pinned)
        {
            return Some(player);
        }
        // The largest pair wins: the better status first, then the later change.
        self.shown().max_by_key(|p| (p.status.score(), p.changed))
    }

    /// The players not Stopped, in discovery order.
    pub fn shown(&self) -> impl Iterator<Item = &Player> {
        self.list.iter().filter(|p| p.status != Status::Stopped)
    }

    /// Whether the player of this well-known name is followed, whatever its status.
    pub fn has_name(&self, bus_name: &str) -> bool {
        self.list.iter().any(|p| p.bus_name == bus_name)
    }

    /// The player that owns the unique name `unique` (`:1.42`), whatever its status.
    pub fn get(&self, unique: &str) -> Option<&Player> {
        self.list.iter().find(|p| p.unique == unique)
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
