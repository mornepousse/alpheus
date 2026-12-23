//! Hyprland, pure parsing (no I/O here, see sources::hypr, which names the
//! two sockets): lines from the event stream ("name>>data") and JSON
//! responses of the four read requests. The stream never gives back the
//! initial state nor past urgency: state comes from the JSON responses,
//! urgency from `urgent>>` events alone.

pub mod address;
pub mod effect;
pub mod event;
pub mod responses;
pub mod snapshot;
mod wire;

use crate::state::compositor_state::CompositorState;
use crate::state::toplevel::Toplevel;
use crate::state::window::Window;
use crate::state::workspace::Workspace;
use effect::Effect;
use event::Event;
use snapshot::Snapshot;
use std::collections::BTreeSet;
use std::time::Duration;

/// A compositor's screencast release counts only after this hold: Hyprland sends a short blip for a
/// screenshot. See docs/decisions.md, "A compositor's screencast release counts
/// after a one-second hold".
pub const CAST_HOLD: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct Model {
    snapshot: Snapshot,
    urgent: BTreeSet<String>,
    active: Option<String>,
    window: Option<Window>,
    casting: bool,
}

impl Model {
    /// New state read: replaces the old one. Urgency only ever comes from
    /// the stream, we keep it for windows that still exist.
    pub fn set_snapshot(&mut self, s: Snapshot) {
        self.urgent.retain(|a| s.windows.contains_key(a));
        match &s.active {
            Some((a, w)) => {
                self.active = Some(a.clone());
                self.window = Some(w.clone());
            }
            None => {
                self.active = None;
                self.window = None;
            }
        }
        self.snapshot = s;
    }

    pub fn apply(&mut self, e: &Event) -> Effect {
        match e {
            Event::Structure => Effect::Reread,
            Event::Closed(a) => {
                self.urgent.remove(a);
                Effect::Reread
            }
            Event::ActiveWindow(w) => {
                if &self.window == w {
                    Effect::Nothing
                } else {
                    self.window = w.clone();
                    Effect::Changed
                }
            }
            Event::Focus(a) => {
                let focus_changed = self.active != *a;
                self.active = a.clone();
                // Most recently focused first, like focusHistoryID at the next
                // reread: the launcher lists the previous window first.
                let order_changed = match a.as_ref().and_then(|a| self.snapshot.clients.iter().position(|c| &c.address == a)) {
                    Some(i) if i != 0 => {
                        let c = self.snapshot.clients.remove(i);
                        self.snapshot.clients.insert(0, c);
                        true
                    }
                    _ => false,
                };
                let urgency_cleared = a.as_ref().is_some_and(|a| self.urgent.remove(a));
                // The window's title, if it changed, arrives through
                // `activewindow`: only the toplevel order and the `focused`
                // flag are this event's business.
                if focus_changed || order_changed || urgency_cleared { Effect::Changed } else { Effect::Nothing }
            }
            Event::Title { address, title } => {
                // Any window's title is kept for the launcher's list, silently:
                // it is published with the next state, never an extra wake-up.
                if let Some(c) = self.snapshot.clients.iter_mut().find(|c| &c.address == address) {
                    c.title.clone_from(title);
                }
                match (&self.active, &mut self.window) {
                    (Some(a), Some(w)) if a == address && &w.title != title => {
                        w.title = title.clone();
                        Effect::Changed
                    }
                    _ => Effect::Nothing,
                }
            }
            Event::Urgent(a) => {
                if self.active.as_ref() != Some(a) && self.urgent.insert(a.clone()) {
                    Effect::Changed
                } else {
                    Effect::Nothing
                }
            }
            Event::Screencast(on) => {
                if self.casting == *on {
                    Effect::Nothing
                } else {
                    self.casting = *on;
                    Effect::Changed
                }
            }
            Event::Ignore => Effect::Nothing,
        }
    }

    pub fn state(&self) -> CompositorState {
        let urgent: BTreeSet<i64> = self.urgent.iter().filter_map(|a| self.snapshot.windows.get(a)).copied().collect();
        let workspaces = self
            .snapshot
            .workspaces
            .iter()
            .zip(&self.snapshot.ids)
            .map(|(w, id)| Workspace { urgent: urgent.contains(id), ..w.clone() })
            .collect();
        let mut toplevels: Vec<Toplevel> = self
            .snapshot
            .clients
            .iter()
            .map(|c| Toplevel {
                selector: format!("address:0x{}", c.address),
                class: c.class.clone(),
                title: c.title.clone(),
                workspace: c.workspace.clone(),
                focused: self.active.as_deref() == Some(c.address.as_str()),
                pid: c.pid,
            })
            .collect();
        if let Some(i) = toplevels.iter().position(|t| t.focused) {
            let focused = toplevels.remove(i);
            toplevels.push(focused);
        } else if !toplevels.is_empty() {
            // No window is currently reported as active (a layer-shell
            // surface, like the launcher, may have grabbed exclusive focus,
            // or Hyprland's `activewindow` response was simply empty):
            // `clients[0]` is still the most recently used window by
            // `focusHistoryID`, so keep it last, as if it were still
            // "focused".
            let most_recent = toplevels.remove(0);
            toplevels.push(most_recent);
        }
        CompositorState {
            workspaces,
            window: self.window.clone(),
            toplevels,
            casting: self.casting,
            cast_hold: CAST_HOLD,
            ..Default::default()
        }
    }
}
