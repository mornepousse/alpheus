//! `Kinds`, the passive kinds' trigger memories and what each source's message means.

use crate::osd::passive::Passive;
use crate::osd::passive::track_watch::TrackWatch;
use crate::osd::pill::Pill;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Instant;

/// The passive kinds' trigger memories, one per kind, and what each source's message means.
#[derive(Debug, Clone, Default)]
pub struct Kinds {
    pub bluetooth: Passive<bool>,
    pub dnd: Passive<bool>,
    pub profile: Passive<Profile>,
    pub layout: Passive<String>,
    pub track: TrackWatch,
}

impl Kinds {
    /// BlueZ's state: a power flip shows, never a device connecting or leaving (only the power is
    /// compared). No adapter, or the bus down: a reset.
    pub fn bluetooth(&mut self, s: Option<&BtState>, now: Instant) -> Option<Pill> {
        let powered = match s {
            Some(BtState::On { .. }) => Some(true),
            Some(BtState::Off) => Some(false),
            Some(BtState::Absent) | None => None,
        };
        self.bluetooth.hear(powered, now).map(Pill::Bluetooth)
    }

    /// The bell's view: do-not-disturb, only while alpheus holds the notification name (otherwise
    /// another server decides, and the flag shows nothing real).
    pub fn dnd(&mut self, view: NotifyView, now: Instant) -> Option<Pill> {
        let dnd = if view.serving { Some(view.dnd) } else { None };
        self.dnd.hear(dnd, now).map(Pill::Dnd)
    }

    /// power-profiles-daemon's active profile; none active, or the bus down: a reset.
    pub fn profile(&mut self, s: Option<&ProfileState>, now: Instant) -> Option<Pill> {
        self.profile.hear(s.and_then(|s| s.active), now).map(Pill::Profile)
    }

    /// The compositor's keyboard layout: a new name shows. Most compositor messages are a focus or
    /// a workspace change with the same name: those are answered before the name is copied. No
    /// name, or the compositor down: a reset.
    pub fn layout(&mut self, s: Option<&CompositorState>, now: Instant) -> Option<Pill> {
        let name = s.and_then(|s| s.layout.as_ref());
        if name.is_some() && self.layout.last.as_ref() == name {
            return None;
        }
        self.layout.hear(name.cloned(), now).map(Pill::Layout)
    }

    /// The active player's view: a new title while playing (`TrackWatch`).
    pub fn track(&mut self, view: Option<&MediaView>, now: Instant) -> Option<Pill> {
        self.track.hear(view, now).map(Pill::Track)
    }
}
