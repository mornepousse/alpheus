//! `Watch`, the sound's trigger rules: which change of the default sink or source shows a pill.

use crate::osd::heard::Heard;
use crate::osd::pill::Pill;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_sources::sound::device_name::DeviceName;
use alpheus_sources::sound::sound_state::SoundState;
use std::time::Duration;
use std::time::Instant;

/// After startup, a pw-dump restart, or a default device appearing or switching: no pill. See docs/decisions.md, "A sound change within a second of a start or a new default
/// device shows nothing".
pub const GRACE: Duration = Duration::from_secs(1);

/// The trigger rules' memory: the last sound state, each stream's grace, and the sink switched to
/// whose volume is not known yet (its card waits for it, inside that switch's grace).
#[derive(Debug, Clone, Default)]
pub struct Watch {
    last: Option<SoundState>,
    sink_grace: Option<Instant>,
    source_grace: Option<Instant>,
    card_pending: Option<String>,
}

/// One stream's change (a stream is the default sink or the default source).
enum Change {
    Nothing,
    Level(Volume),
    /// A switch (or a level while its card shows): the name card.
    Card(Volume),
}

impl Watch {
    /// A sound message (`None`: the source went down), at `now`. `card`: the sink's name card is
    /// on screen (`Osd::sound` knows).
    pub fn sound(&mut self, s: Option<&SoundState>, now: Instant, card: bool) -> Heard {
        let Some(new) = s else {
            self.last = None;
            self.card_pending = None;
            return Heard::Quiet;
        };
        // `replace` stores the new state and gives back the one that was there: None for the first
        // state after a start or a restart, which becomes the baseline.
        let Some(old) = self.last.replace(new.clone()) else {
            self.sink_grace = Some(now + GRACE);
            self.source_grace = Some(now + GRACE);
            self.card_pending = None;
            return Heard::Baseline;
        };
        let sink = side(
            (old.sink_name.as_ref(), old.sink),
            (new.sink_name.as_ref(), new.sink),
            moved,
            card,
            &mut self.sink_grace,
            Some(&mut self.card_pending),
            now,
        );
        let source = side(
            (old.source_name.as_ref(), old.source),
            (new.source_name.as_ref(), new.source),
            flipped,
            false,
            &mut self.source_grace,
            None,
            now,
        );
        // The sink comes first: a message that changes both the sink and the microphone shows the
        // sink.
        match (sink, source) {
            (Change::Level(v), _) => Heard::Show(Pill::Volume(v)),
            (Change::Card(v), _) => {
                let label = match new.sink_name.as_ref() {
                    Some(name) => name.label.clone(),
                    None => String::new(),
                };
                Heard::Show(Pill::Sink { label, volume: v })
            }
            (Change::Nothing, Change::Level(v)) => Heard::Show(Pill::Mic(v)),
            // The source has no name card: its switch shows nothing.
            (Change::Nothing, Change::Card(_) | Change::Nothing) => Heard::Quiet,
        }
    }
}

/// A change worth a sink pill: the mute flipped, or the level moved. Percents are integers (as
/// wpctl and the bar show them), so a level that moved less than half a point never gets here. See
/// docs/decisions.md, "The OSD counts a volume change in whole percent".
pub fn moved(a: Volume, b: Volume) -> bool {
    a.muted != b.muted || a.percent != b.percent
}

/// A change worth a microphone pill: its mute flipped. Never its level: WebRTC apps move the capture
/// gain during a call. See docs/decisions.md, "The microphone pill shows only when its mute flips".
pub fn flipped(a: Volume, b: Volume) -> bool {
    a.muted != b.muted
}

/// The default is another device now: a new grace; the card of the new one, or its wait for a
/// volume not known yet. (`pending` is an `Option` holding a reference that can change the value;
/// `as_deref_mut` borrows it again, so it can still be used below.)
fn switched(
    b: &DeviceName,
    volume: Option<Volume>,
    quiet: bool,
    grace: &mut Option<Instant>,
    mut pending: Option<&mut Option<String>>,
    now: Instant,
) -> Change {
    *grace = Some(now + GRACE);
    if let Some(p) = pending.as_deref_mut() {
        *p = None;
    }
    match volume {
        Some(v) if !quiet => Change::Card(v),
        // Not known yet: the card waits for it, unless an earlier grace keeps quiet.
        None if !quiet => {
            if let Some(p) = pending {
                *p = Some(b.node.clone());
            }
            Change::Nothing
        }
        _ => Change::Nothing,
    }
}

/// The default device is unchanged. `waited` is the node name taken out of `pending` if this very
/// node was the one whose card waited for its volume.
fn unchanged(
    b: &DeviceName,
    (old, new): (Option<Volume>, Option<Volume>),
    (worth, inside, card): (fn(Volume, Volume) -> bool, bool, bool),
    mut pending: Option<&mut Option<String>>,
) -> Change {
    let mut waited = None;
    if let Some(p) = pending.as_deref_mut()
        && p.as_deref() == Some(b.node.as_str())
    {
        waited = p.take();
    }
    match (old, new) {
        (None, Some(v)) if waited.is_some() && inside => Change::Card(v),
        (None, None) => {
            // Still waiting for it: put the name back.
            if let Some(p) = pending
                && let Some(n) = waited
            {
                *p = Some(n);
            }
            Change::Nothing
        }
        (Some(a), Some(v)) if worth(a, v) && !inside => Change::Level(v),
        (Some(a), Some(v)) if worth(a, v) && card => Change::Card(v),
        // Inside the grace with no card shown, unmoved, or a volume not known before
        // (known again: the new level is the baseline) or not known now: no pill.
        _ => Change::Nothing,
    }
}

/// One stream (the sink or the source), from (`name`, `volume`) before to after. `worth`: what
/// counts as a change; `card`: a name card is on screen (a change inside the grace updates it);
/// `pending`: the node whose card waits for its volume (None for the source: it has no card).
/// `grace` is the stream's grace end: it is set here when a default appears, goes or switches.
fn side(
    old: (Option<&DeviceName>, Option<Volume>),
    new: (Option<&DeviceName>, Option<Volume>),
    worth: fn(Volume, Volume) -> bool,
    card: bool,
    grace: &mut Option<Instant>,
    pending: Option<&mut Option<String>>,
    now: Instant,
) -> Change {
    // Inside the grace: before its end (at exactly its end it is over).
    let inside = match *grace {
        Some(end) => now < end,
        None => false,
    };
    // A grace keeps quiet unless the name card is on screen (then a change updates the card).
    let quiet = inside && !card;
    match (old.0, new.0) {
        // The default is another device now.
        (Some(a), Some(b)) if a.node != b.node => switched(b, new.1, quiet, grace, pending, now),
        // The default device is unchanged.
        (Some(_), Some(b)) => unchanged(b, (old.1, new.1), (worth, inside, card), pending),
        (None, None) => Change::Nothing,
        // A default appeared or went: its levels settle (WirePlumber restores them) in silence.
        _ => {
            *grace = Some(now + GRACE);
            if let Some(p) = pending {
                *p = None;
            }
            Change::Nothing
        }
    }
}
