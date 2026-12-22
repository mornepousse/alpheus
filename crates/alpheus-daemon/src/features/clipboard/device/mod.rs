//! The data-control device under its own owner (docs/decisions.md, "The data-control device has one
//! owner, which the history and voice request"): the manager's bound device, the read deadline's
//! timer, the protocol bound and the `finished` flag. Nothing here knows the history. Never logs.

use crate::deadline::DeadlineTimer;
use crate::features::clipboard::app::Destroy;
use crate::features::clipboard::control::{self, Control, Offer};
use crate::features::clipboard::offer::{Pick, READ_DEADLINE, Seen, Skip, Verdict, order};
use crate::wayland::{App, Binder};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use std::time::Instant;

/// Who asks for the device: the history, voice's selections, or both. Neither: no device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wants {
    pub history: bool,
    pub voice: bool,
}

impl Wants {
    /// What `[clipboard]` and `[voice]` ask for.
    pub(crate) fn of(config: &alpheus_config::config::BarConfig) -> Wants {
        Wants { history: config.clipboard.enabled, voice: config.voice.reads() }
    }

    /// Somebody asks: the device is bound.
    pub(crate) fn any(self) -> bool {
        self.history || self.voice
    }
}

pub(crate) struct DataDevice {
    pub(crate) control: Control,
    /// Voice asked: the latest selection and primary offers are held, unread, for its key.
    voice: bool,
    held_selection: Option<(Offer, Instant)>,
    held_primary: Option<(Offer, Instant)>,
    /// The read deadline, armed only while a read is pending.
    timer: DeadlineTimer,
    /// Which protocol was bound: the start line's.
    protocol: &'static str,
    /// The device was re-made once after a `finished` with no seat event since (see `refinish`).
    refinished: bool,
}

/// A `finished` device is made again once, then only after a seat event: a compositor that
/// finishes each new device cannot loop us. True when this `finished` may re-attach.
pub(crate) fn refinish(refinished: &mut bool) -> bool {
    !std::mem::replace(refinished, true)
}

/// The read's deadline, if a read started at `started`.
pub(crate) fn read_deadline(started: Option<Instant>) -> Option<Instant> {
    started.map(|t| t + READ_DEADLINE)
}

/// What a new selection offer asks of the device: held for voice, read into the history.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub hold: bool,
    pub read: Option<&'static str>,
}

/// The history reads only an offer its verdict allows, and only when it exists; voice holds it.
pub(crate) fn plan(wants: Wants, verdict: Verdict) -> Plan {
    let read = match verdict {
        Verdict::Read(mime) if wants.history => Some(mime),
        _ => None,
    };
    Plan { hold: holds(wants.voice, matches!(verdict, Verdict::Skip(Skip::Quiet))), read }
}

/// Voice holds an offer only when it asks, and never one that arrived in the password quiet window
/// (as the history refuses it): the key would read a password.
pub(crate) fn holds(voice: bool, quiet: bool) -> bool {
    voice && !quiet
}

/// Puts `new` in `slot`, stamped `now`, the offer it replaces destroyed; when voice does not ask
/// (`wanted` false) nothing is kept and `new` is destroyed at once. `None` clears the slot.
pub(crate) fn hold<T: Destroy>(slot: &mut Option<(T, Instant)>, new: Option<T>, wanted: bool, now: Instant) {
    if let Some((old, _)) = slot.take() {
        old.destroy();
    }
    match new {
        Some(new) if wanted => *slot = Some((new, now)),
        Some(new) => new.destroy(),
        None => {}
    }
}

/// Whether a read started at `started` has run out of time at `now`.
pub(crate) fn expired(started: Option<Instant>, now: Instant) -> bool {
    read_deadline(started).is_some_and(|d| now >= d)
}

/// A deadline came: whether the history's read is dropped. Only voice's read running out leaves it
/// alone, unless it ran out too.
pub(crate) fn drops_history_read(history: Option<Instant>, voice_ran_out: impl FnOnce() -> bool, now: Instant) -> bool {
    expired(history, now) || !voice_ran_out()
}

/// The history exists only when it is asked for.
pub(crate) fn history_for(wants: Wants) -> Option<crate::features::clipboard::history::History> {
    wants.history.then(Default::default)
}

/// What a change of `[clipboard] enabled` does to the device and the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClipMove {
    Keep,
    /// Nobody had asked: the data-control manager is bound.
    Bind,
    /// Nobody asks any more: the device, the manager and the history go.
    Drop,
    /// The device stays (voice asks); the history starts empty or is wiped and dropped.
    History,
}

/// From what is bound (`Some(has a history)`, None: nothing) to what `wants` asks.
pub(crate) fn clipboard_move(bound: Option<bool>, wants: Wants) -> ClipMove {
    match bound {
        None if wants.any() => ClipMove::Bind,
        Some(_) if !wants.any() => ClipMove::Drop,
        Some(history) if history != wants.history => ClipMove::History,
        None | Some(_) => ClipMove::Keep,
    }
}

/// The earlier of the two reads' deadlines (the history's and voice's), if either is pending.
pub(crate) fn deadline_for(history: Option<Instant>, voice: Option<Instant>) -> Option<Instant> {
    match (read_deadline(history), read_deadline(voice)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

impl DataDevice {
    /// The manager bound, or None (no data-control protocol).
    pub(crate) fn bind(globals: &impl Binder, qh: &QueueHandle<App>, wants: Wants) -> Option<DataDevice> {
        let (control, protocol) = control::bind(globals, qh, wants.voice)?;
        Some(DataDevice {
            control,
            voice: wants.voice,
            held_selection: None,
            held_primary: None,
            timer: DeadlineTimer::new(),
            protocol,
            refinished: false,
        })
    }

    /// Voice holds the selections.
    pub(crate) fn wants_voice(&self) -> bool {
        self.voice
    }

    /// The latest selection offer (or none), stamped `now`.
    pub(crate) fn hold_selection(&mut self, new: Option<Offer>, now: Instant) {
        hold(&mut self.held_selection, new, self.voice, now);
    }

    /// The latest primary offer (or none), stamped `now`.
    pub(crate) fn hold_primary(&mut self, new: Option<Offer>, quiet: bool, now: Instant) {
        hold(&mut self.held_primary, new, holds(self.voice, quiet), now);
    }

    /// The held offer a pick reads (a handle on the same proxy; the slot still owns its end).
    pub(crate) fn held(&self, pick: Pick) -> Option<Offer> {
        let slot = if pick == Pick::Primary { &self.held_primary } else { &self.held_selection };
        slot.as_ref().map(|(offer, _)| offer.clone())
    }

    /// When the newest held offer arrived (the read key replaces a reading only with a newer one).
    pub(crate) fn newest(&self) -> Option<Instant> {
        [&self.held_selection, &self.held_primary].into_iter().filter_map(|slot| slot.as_ref().map(|(_, at)| *at)).max()
    }

    /// What the read key reads, best first.
    pub(crate) fn picks(&self, quiet: bool) -> Vec<Pick> {
        let seen = |slot: &Option<(Offer, Instant)>| slot.as_ref().map(|(offer, at)| Seen::of(&offer.mime_types(), *at));
        order(seen(&self.held_primary), seen(&self.held_selection), quiet)
    }

    /// Both held offers destroyed.
    fn release(&mut self) {
        hold(&mut self.held_selection, None, false, Instant::now());
        hold(&mut self.held_primary, None, false, Instant::now());
    }

    /// Whether the protocol bound is `ext-data-control-v1` (else the wlr one).
    pub(crate) fn is_ext(&self) -> bool {
        self.protocol == control::EXT_NAME
    }

    /// The tracked seat appeared (the device follows it) or went (the device is destroyed: true).
    pub(crate) fn follow(&mut self, seat: Option<&WlSeat>, qh: &QueueHandle<App>) -> bool {
        self.refinished = false;
        match seat {
            Some(seat) => {
                self.control.attach(seat, qh);
                false
            }
            None => {
                self.release();
                self.control.detach();
                true
            }
        }
    }

    /// The device of `seat`, made once.
    pub(crate) fn attach(&mut self, seat: &WlSeat, qh: &QueueHandle<App>) {
        self.control.attach(seat, qh);
    }

    /// The compositor finished the device: it is destroyed. True when a new one may be made.
    pub(crate) fn finished(&mut self) -> bool {
        self.release();
        self.control.detach();
        refinish(&mut self.refinished)
    }

    /// The device goes (the daemon stops).
    pub(crate) fn shutdown(&mut self) {
        self.release();
        self.control.detach();
    }

    /// Arms the read deadline at `deadline`, or disarms it.
    pub(crate) fn sync_timer(&mut self, handle: Option<&LoopHandle<'static, App>>, deadline: Option<Instant>, fire: fn(&mut App, Instant)) {
        self.timer.sync_opt(handle, deadline, fire);
    }

    /// The deadline's callback ran: the timer's source is gone.
    pub(crate) fn fired(&mut self) {
        self.timer.fired();
    }
}

#[cfg(test)]
mod tests;
