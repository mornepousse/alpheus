//! Mpris's intake: the answers to its calls and the signals it follows.

use super::{Ask, Mpris};
use crate::codec::reply::Reply;
use crate::codec::signal::Signal;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::outbox::Outbox;
use alpheus_sources::session::players::need::Need;
use alpheus_sources::session::players::position_sync::PositionSync;
use alpheus_sources::session::players::{MAX_PLAYERS, MPRIS_PREFIX};
use alpheus_sources::session::value::Value;
use std::time::Instant;

/// Error replies meaning the player is gone or is no MPRIS player: its entry goes. Our own
/// 2 s timeout is not among them: a player busy for 2 s keeps its place, and its next
/// PropertiesChanged fills it in.
const GONE: [&str; 3] =
    ["org.freedesktop.DBus.Error.ServiceUnknown", "org.freedesktop.DBus.Error.NoReply", "org.freedesktop.DBus.Error.UnknownMethod"];

impl Mpris {
    /// Applies a change (GetAll, a Metadata Get, PropertiesChanged) to a followed player; an
    /// invalidated Metadata is re-read once, never twice in flight. Anyone else's is dropped.
    fn apply(&mut self, out: &mut impl Outbox, unique: &str, changed: &[(String, Value)], invalidated: &[String]) {
        if self.players.get(unique).is_none() {
            return;
        }
        // While the popup is open, a status or track change moves the position elsewhere: read it
        // again. Closed, nothing is cloned and the position Players::apply cleared stays unknown
        // until `popup_opened` reads it.
        let before = if self.seeked_rule { self.moment(unique) } else { None };
        let applied = self.players.apply(unique, changed, invalidated);
        self.stale |= applied.visible;
        if let Need::Metadata(u) = applied.need {
            let asked = self.asks.values().any(|a| matches!(a, Ask::Metadata(x) if *x == u));
            if !asked {
                self.ask_player(out, &u, |dest| Call::PlayerMetadata { dest }, Ask::Metadata);
            }
        }
        if before.is_some() && before != self.moment(unique) {
            self.ask_position(out, unique.to_string());
        }
    }

    pub fn answer(&mut self, out: &mut impl Outbox, id: CallId, reply: Result<Reply, CallError>) {
        let Some(why) = self.asks.remove(&id) else { return };
        match (why, reply) {
            (Ask::List(_), Ok(Reply::Names(names))) => {
                self.listed = true;
                // A listing after arrivals (`relist`) skips the names already followed, resolving or
                // waiting.
                let wanted: Vec<String> = names
                    .into_iter()
                    .filter(|n| self.followed(n) && !self.players.has_name(n) && !self.waiting.contains(n))
                    .filter(|n| !self.asks.values().any(|a| matches!(a, Ask::Owner(x, _) if x == n)))
                    .collect();
                self.waiting.extend(wanted);
                self.resolve_waiting(out);
                self.waiting.truncate(MAX_PLAYERS);
            }
            (Ask::List(again), Err(e)) => {
                if !again {
                    (self.log)(&format!("media: the players could not be listed ({})", e.word()));
                }
                // Lost to our own timeout (a slow bus at login): asked once more, at once.
                if !again && e == CallError::Timeout {
                    self.ask(out, Call::ListNames, Ask::List(true));
                }
            }
            (Ask::Owner(name, _), Ok(Reply::Owner(unique))) => {
                self.arrive(out, &name, &unique);
                self.resolve_waiting(out);
            }
            // Lost to our own timeout: asked once more, in the slot it frees.
            (Ask::Owner(name, false), Err(CallError::Timeout)) => {
                if self.room() {
                    self.ask(out, Call::GetNameOwner { name: name.clone() }, Ask::Owner(name, true));
                } else {
                    self.resolve_waiting(out);
                }
            }
            // Gone between ListNames and GetNameOwner (NameHasNoOwner), or lost twice: nothing to
            // follow, and its slot goes to a waiting name.
            (Ask::Owner(..), _) => self.resolve_waiting(out),
            (Ask::State(u) | Ask::Metadata(u), Ok(Reply::Props(props))) => self.apply(out, &u, &props, &[]),
            (Ask::Identity(u), Ok(Reply::Text(name))) => {
                if self.players.get(&u).is_some() {
                    self.players.set_identity(&u, &name);
                    self.stale = true;
                }
            }
            (Ask::Position(u), Ok(Reply::Position(us))) => {
                self.players.set_position(&u, PositionSync { at: Instant::now(), us: u64::try_from(us).unwrap_or(0) });
            }
            (Ask::State(u) | Ask::Identity(u) | Ask::Metadata(u) | Ask::Position(u), Err(CallError::Remote(e)))
                if GONE.contains(&e.as_str()) =>
            {
                self.leave(&u);
            }
            // A timeout, a malformed answer, a missing Identity: the player stays as it is.
            _ => {}
        }
    }

    /// True for an MPRIS signal (NameOwnerChanged of an `org.mpris.MediaPlayer2.*` name, a Player
    /// PropertiesChanged, Seeked): the consumer's, never the tray host's. PropertiesChanged and
    /// Seeked count only from a followed player's unique name: their rules carry no sender, so any
    /// peer may broadcast them.
    pub fn signal(&mut self, out: &mut impl Outbox, s: &Signal) -> bool {
        match s {
            Signal::NameOwnerChanged { name, old, new } if name.starts_with(MPRIS_PREFIX) => {
                if self.followed(name) {
                    // Fresher than a GetNameOwner still in flight for this name, or its wait: that
                    // answer is dropped, the wait ends.
                    self.asks.retain(|_, a| !matches!(a, Ask::Owner(n, _) if n == name));
                    self.waiting.retain(|n| n != name);
                    // The slot it held, if it was in flight, goes to a waiting name.
                    self.resolve_waiting(out);
                    // A restart is one signal with both owners: the old one goes, the new one comes.
                    if !old.is_empty() {
                        self.release(out, name, old);
                    }
                    if !new.is_empty() {
                        self.arrive(out, name, new);
                    }
                }
                // The bus answers again: a listing lost at startup is asked once more.
                if !new.is_empty() {
                    self.relist(out);
                }
                true
            }
            Signal::PlayerProps { sender, changed, invalidated } => {
                self.apply(out, sender, changed, invalidated);
                true
            }
            Signal::Seeked { sender, us } => {
                // Followed only while the popup is open (the rule exists only then); a stray one
                // after the RemoveMatch, or from a sender that is no player, changes nothing. The
                // position is not in the bar's view: nothing to rebuild.
                if self.seeked_rule && self.players.get(sender).is_some() {
                    self.players.set_position(sender, PositionSync { at: Instant::now(), us: u64::try_from(*us).unwrap_or(0) });
                }
                true
            }
            _ => false,
        }
    }
}
