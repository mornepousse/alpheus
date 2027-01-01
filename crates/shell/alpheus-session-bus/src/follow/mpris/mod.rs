//! The MPRIS consumer. It finds the players on the session bus, follows their
//! state into `media::Players` (pure), and sends them PlayPause, Next or Previous.
//!
//! It owns no connection. It rides whichever `Outbox` hosts it: the tray's, or the bar's own
//! session link (link.rs). It speaks only through the closed `Call`, `Reply` and `Signal`
//! vocabulary, so it never names the dbus crate.
//!
//! Every call goes to a unique name (from `GetNameOwner` or `NameOwnerChanged`), never to a
//! well-known name, so a call cannot reach a new owner by surprise. Never name a function
//! `method_call` here: the guardrails count that substring.
//!
//! Never:
//! - open a connection of its own: it rides the tray's or the bar's link, and never a second one;
//! - poll a player: the players are listed at start and followed through `NameOwnerChanged` and
//!   `PropertiesChanged`, and the position is read only while the popup is open
//!   (docs/decisions.md, "The media popup computes the position, and reads it only while open");
//! - send anything but the playback controls and relative `Seek` (only when `CanSeek` is true):
//!   no volume, no raise (docs/features/media.md).
//!
//! See: docs/features/media.md ("How it is built"), docs/features/notifications.md (the panel's
//! card).

mod ask;
mod inventory;
mod replies;
pub mod view_fn;

#[cfg(test)]
mod tests;

use crate::follow::mpris::view_fn::{ViewFn, no_view};
use crate::wire::call::Call;
use crate::wire::call::call_id::CallId;
use crate::wire::names::{MPRIS_OWNER_RULE, MPRIS_PROPERTIES_RULE, MPRIS_SEEKED_RULE};
use crate::wire::outbox::Outbox;
use alpheus_config::modules::media_config::MediaConfig;
pub use alpheus_sources::session::players;
use alpheus_vocab::media::control::Control;
use alpheus_vocab::media::media_view::MediaView;
use ask::Ask;
use players::Players;
use players::status::Status;
// What tests.rs reaches through `use super::*`.
#[cfg(test)]
use crate::codec::reply::Reply;
#[cfg(test)]
use crate::codec::signal::Signal;
#[cfg(test)]
use crate::wire::call::call_error::CallError;
#[cfg(test)]
use players::MAX_PLAYERS;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

pub struct Mpris {
    players: Players,
    view_with: ViewFn,
    asks: HashMap<CallId, Ask>,
    ignore: Vec<String>,
    title_max: u16,
    /// What `take_view_change` last handed out.
    shown: Option<MediaView>,
    /// Something the view depends on may have moved since `shown` was built: `take_view_change`
    /// builds the view (an allocation, `truncate_title`) only then, never on every batch.
    stale: bool,
    /// The cap was reached and logged; cleared when a player leaves.
    full: bool,
    /// Listed names not resolved yet (MAX_PLAYERS at most, in listing order): the followed players
    /// plus the names in flight (`Ask::Owner`) stay within MAX_PLAYERS, so the rest wait here for
    /// a resolution to end — a failed one frees its slot for the next.
    waiting: Vec<String>,
    /// A ListNames was answered. Until then (lost twice to our timeout, at login on a slow bus), the
    /// next MPRIS arrival lists again: players already running are found without a timer.
    listed: bool,
    /// The Seeked rule is on: the popup is open.
    seeked_rule: bool,
    log: fn(&str),
    /// How many times `take_view_change` built the view (the tests' witness of `stale`).
    #[cfg(test)]
    built: usize,
}

impl Mpris {
    pub fn start(out: &mut impl Outbox, cfg: &MediaConfig) -> Mpris {
        Mpris::start_logged(out, cfg, alpheus_base::log::write)
    }

    /// The two rules first, sent with no reply (nothing pending for them), so no arrival slips
    /// between them and the list; then the one ListNames (pending, 2 s deadline).
    pub fn start_logged(out: &mut impl Outbox, cfg: &MediaConfig, log: fn(&str)) -> Mpris {
        out.send(Call::AddMatch { rule: MPRIS_OWNER_RULE.to_string() });
        out.send(Call::AddMatch { rule: MPRIS_PROPERTIES_RULE.to_string() });
        let mut m = Mpris {
            players: Players::default(),
            view_with: no_view,
            asks: HashMap::new(),
            ignore: cfg.ignore.clone(),
            title_max: cfg.title_max,
            shown: None,
            stale: false,
            full: false,
            waiting: Vec::new(),
            listed: false,
            seeked_rule: false,
            log,
            #[cfg(test)]
            built: 0,
        };
        m.ask(out, Call::ListNames, Ask::List(false));
        m
    }

    fn ask(&mut self, out: &mut impl Outbox, call: Call, why: Ask) {
        let id = out.call(call);
        self.asks.insert(id, why);
    }

    /// Asks `unique` (a followed player) one question. The destination is the owner table's own
    /// value, so a player call never goes to a name the table does not hold: only unique names
    /// enter it (`arrive`).
    fn ask_player(&mut self, out: &mut impl Outbox, unique: &str, call: fn(String) -> Call, why: fn(String) -> Ask) {
        if let Some(dest) = self.players.get(unique).map(|p| p.unique.clone()) {
            self.ask(out, call(dest.clone()), why(dest));
        }
    }

    pub fn owns(&self, id: CallId) -> bool {
        self.asks.contains_key(&id)
    }

    /// PlayPause, Next or Previous to the active player, if it can: sent
    /// with no reply expected, so nothing is pending and no timer arms. The destination is the
    /// owner table's unique name.
    pub fn control(&mut self, out: &mut impl Outbox, c: Control) {
        if let Some(p) = self.players.active().filter(|p| p.can(c)) {
            out.send(Call::PlayerControl { dest: p.unique.clone(), member: c });
        }
    }

    /// Relative `Seek(offset_us)` to the active player when it advertises `CanSeek` and `offset_us`
    /// is non-zero, followed by a position resync for players that do not emit `Seeked`.
    pub fn seek(&mut self, out: &mut impl Outbox, offset_us: i64) {
        if offset_us == 0 {
            return;
        }
        if let Some(dest) = self.players.active().filter(|p| p.caps.seek).map(|p| p.unique.clone()) {
            out.send(Call::PlayerSeek { dest, offset_us });
            self.resync_active(out);
        }
    }

    /// `Pause` or `Play` to the one player of the unique name `unique`, if it exists and can: sent
    /// with no reply, like `control`. For the automatic behaviours, which name their player.
    pub fn control_player(&mut self, out: &mut impl Outbox, unique: &str, c: Control) {
        if let Some(p) = self.players.get(unique).filter(|p| p.can(c)) {
            out.send(Call::PlayerControl { dest: p.unique.clone(), member: c });
        }
    }

    /// Pins the player of `bus_name` (the popup's choice); an unknown name changes nothing.
    pub fn pin(&mut self, bus_name: &str) {
        if self.players.has_name(bus_name) {
            self.players.pin(bus_name);
            self.stale = true;
        }
    }

    /// The popup opened: `Seeked` is followed from now on (once), and the active player's
    /// position is read — never trusted from an earlier open, since a seek in the player's own
    /// window may have sent no Seeked at all.
    pub fn popup_opened(&mut self, out: &mut impl Outbox) {
        if !self.seeked_rule {
            out.send(Call::AddMatch { rule: MPRIS_SEEKED_RULE.to_string() });
            self.seeked_rule = true;
        }
        self.resync_active(out);
    }

    /// The popup closed: the Seeked rule goes (once). Positions already read stay; they are read
    /// again at the next open.
    pub fn popup_closed(&mut self, out: &mut impl Outbox) {
        if self.seeked_rule {
            out.send(Call::RemoveMatch { rule: MPRIS_SEEKED_RULE.to_string() });
            self.seeked_rule = false;
        }
    }

    /// One `Get Position` for the active player (the popup opened, a player was pinned in it).
    pub fn resync_active(&mut self, out: &mut impl Outbox) {
        if let Some(unique) = self.players.active().map(|p| p.unique.clone()) {
            self.ask_position(out, unique);
        }
    }

    fn ask_position(&mut self, out: &mut impl Outbox, unique: String) {
        self.ask(out, Call::PlayerPosition { dest: unique.clone() }, Ask::Position(unique));
    }

    /// What, of `unique`'s state, moves its position elsewhere: its status, its track and its rate —
    /// exactly what makes `Players::apply` forget the position, any field of
    /// the track included. The track and rate as a hash: compared once before and once after a
    /// change, never cloned.
    fn moment(&self, unique: &str) -> Option<(Status, u64)> {
        self.players.get(unique).map(|p| {
            let mut h = DefaultHasher::new();
            p.track.hash(&mut h);
            p.rate.to_bits().hash(&mut h);
            (p.status, h.finish())
        })
    }

    /// The builder of the bar's view (none until given: the view stays empty).
    pub fn with_view(mut self, view: ViewFn) -> Mpris {
        self.view_with = view;
        self
    }

    pub fn players(&self) -> &Players {
        &self.players
    }

    /// The bar's view, built now (it allocates: `truncate_title`). Never per redraw: the wiring
    /// keeps what `take_view_change` handed out.
    pub fn view(&self) -> Option<MediaView> {
        (self.view_with)(&self.players, self.title_max)
    }

    /// The view when it differs from the one last taken (the bar repaints only then). Built only
    /// when something it depends on may have moved since.
    pub fn take_view_change(&mut self) -> Option<Option<MediaView>> {
        if !self.stale {
            return None;
        }
        self.stale = false;
        #[cfg(test)]
        {
            self.built += 1;
        }
        let now = self.view();
        if now == self.shown {
            return None;
        }
        self.shown = now.clone();
        Some(now)
    }
}
