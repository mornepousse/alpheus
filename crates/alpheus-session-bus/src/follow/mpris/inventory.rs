//! Mpris's inventory of players: which names are followed, their arrival, their release and the listing.

use super::{Ask, Mpris};
use crate::wire::call::Call;
use crate::wire::outbox::Outbox;
use alpheus_sources::session::players::{MAX_PLAYERS, MPRIS_PREFIX, Players};

/// A unique name (":1.N"), the only kind of owner the consumer follows: a well-known name could
/// change hands between two calls.
fn is_unique(name: &str) -> bool {
    name.starts_with(':')
}

impl Mpris {
    /// An MPRIS player's name, not ignored (playerctld always is).
    pub(super) fn followed(&self, bus_name: &str) -> bool {
        bus_name.starts_with(MPRIS_PREFIX) && !Players::is_ignored(bus_name, &self.ignore)
    }

    /// Room for one more followed player. The first refusal of a full episode is logged; the rest
    /// are silent.
    pub(super) fn room(&mut self) -> bool {
        if self.players.len() < MAX_PLAYERS {
            return true;
        }
        if !self.full {
            self.full = true;
            (self.log)(&format!("media: {MAX_PLAYERS} players already followed; any more are ignored"));
        }
        false
    }

    /// `bus_name` is owned by `unique`: followed and read once (GetAll, Identity), room permitting.
    /// An owner that is not a unique name never enters the owner table.
    pub(super) fn arrive(&mut self, out: &mut impl Outbox, bus_name: &str, unique: &str) {
        if !is_unique(unique) || !self.room() || !self.players.add(bus_name.to_string(), unique.to_string()) {
            return;
        }
        self.stale = true;
        self.ask_player(out, unique, |dest| Call::PlayerGetAll { dest }, Ask::State);
        self.ask_player(out, unique, |dest| Call::PlayerIdentity { dest }, Ask::Identity);
    }

    /// `bus_name` was released by `unique`: its player goes, only if it is that name's. One
    /// connection may own two MPRIS names (only the first is followed): the second one released
    /// leaves the first one's player alone. When the player goes, that connection may still own a
    /// second name: one ListNames, whatever `listed` says, finds it (`answer` skips the names
    /// already followed or resolving).
    pub(super) fn release(&mut self, out: &mut impl Outbox, bus_name: &str, unique: &str) {
        if self.players.get(unique).is_some_and(|p| p.bus_name == bus_name) {
            self.leave(unique);
            // Not `relist`, which asks only while no listing ever succeeded: here one did, and it
            // skipped that connection's second name (its owner was followed already). That name
            // keeps its owner, so no NameOwnerChanged will ever announce it: only a new listing
            // finds it. One in flight serves several departures (its answer comes after them).
            self.list(out);
        }
    }

    /// The GetNameOwner calls in flight.
    fn resolving(&self) -> usize {
        self.asks.values().filter(|a| matches!(a, Ask::Owner(..))).count()
    }

    /// Resolves the waiting names (GetNameOwner), as many as fit next to the followed players and
    /// the names in flight; the others keep waiting for one of those to end. Full of followed
    /// players with nothing in flight, the rest are ignored (`room` logs it).
    pub(super) fn resolve_waiting(&mut self, out: &mut impl Outbox) {
        while !self.waiting.is_empty() {
            let resolving = self.resolving();
            if self.players.len() + resolving >= MAX_PLAYERS {
                if resolving == 0 {
                    self.waiting.remove(0);
                    self.room();
                    self.waiting.clear();
                }
                return;
            }
            let name = self.waiting.remove(0);
            let asked = self.asks.values().any(|a| matches!(a, Ask::Owner(x, _) if *x == name));
            if !self.players.has_name(&name) && !asked {
                self.ask(out, Call::GetNameOwner { name: name.clone() }, Ask::Owner(name, false));
            }
        }
    }

    /// One ListNames, unless one is in flight already: its answer serves this asker too.
    fn list(&mut self, out: &mut impl Outbox) {
        if !self.asks.values().any(|a| matches!(a, Ask::List(_))) {
            self.ask(out, Call::ListNames, Ask::List(true));
        }
    }

    /// The listing again, after the lost ones (`listed`): once in flight at most.
    pub(super) fn relist(&mut self, out: &mut impl Outbox) {
        if !self.listed {
            self.list(out);
        }
    }

    pub(super) fn leave(&mut self, unique: &str) {
        if self.players.remove_unique(unique) {
            self.full = false;
            self.stale = true;
        }
    }
}
