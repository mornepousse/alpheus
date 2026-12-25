//! What the quick panel shows: the row a section opens on and the window over the lines.
//!
//! The selection is kept on a shown row, and the window follows it.
//!
//! Never: run a command, or panic. Same guardrails as `mod.rs`.

use super::Quick;
use crate::layout::line::{Line, lines};
use crate::layout::row::{Row, shown};
use crate::layout::table::ROWS;
use crate::panel::focus::Focus;
use crate::panel::live::Live;
use alpheus_bar::launch::session::{self, Session};
use alpheus_bar::widgets::list;

impl Quick {
    /// The section `focus` asks for: its row selected and its detail open at once, never a first row
    /// by chance. A section without its row opens on the first one. The reads a detail wants
    /// (discovery, the blocked devices) are taken by the wiring right after the open.
    pub(super) fn focus_on(&mut self, focus: Focus, live: &Live) {
        let rows = shown(live, self);
        self.selected = match focus {
            Focus::Sound if rows.contains(&Row::Volume) => Row::Volume,
            Focus::Bluetooth if rows.contains(&Row::Bluetooth) => Row::Bluetooth,
            Focus::Shield if rows.contains(&Row::Shield) => Row::Shield,
            Focus::Dnd if rows.contains(&Row::Dnd) => Row::Dnd,
            Focus::Battery if rows.contains(&Row::Battery) => Row::Battery,
            // No state read yet, so no row to look for: the detail opens at once and waits for it.
            Focus::Wifi => Row::Wifi,
            Focus::Vpn => Row::Vpn,
            _ => rows.first().copied().unwrap_or(Row::Volume),
        };
        match (focus, self.selected) {
            (Focus::Wifi, _) => (self.wifi.open, self.wifi.awaiting) = (true, true),
            (Focus::Vpn, _) => (self.vpn.open, self.vpn.awaiting) = (true, true),
            (Focus::Bluetooth, Row::Bluetooth) => _ = self.open_bt(live),
            (Focus::Shield, Row::Shield) => _ = self.open_shield(live),
            (Focus::Dnd, Row::Dnd) => _ = self.open_dnd(live),
            _ => {}
        }
    }

    /// Nothing to show at all: the wiring opens nothing, or closes the panel.
    pub fn is_empty(&self, live: &Live) -> bool {
        shown(live, self).is_empty()
    }

    /// The session buttons drawn, left to right.
    pub(crate) fn buttons(&self, live: &Live) -> Vec<Session> {
        session::panel_buttons(live.config, live.session_builtins)
    }

    /// A level sent and not yet read back is forgotten once the default sink switched, or once
    /// pw-dump reports it.
    pub(super) fn fit_volume(&mut self, live: &Live) {
        if self.volume_level.is_some() {
            let sound = live.sound;
            let sink = sound.and_then(|s| s.sink_name.as_ref()).map(|d| d.node.as_str());
            if sink != self.volume_sink.as_deref() {
                // The default sink switched: the level was the old one's, never sent to the new.
                self.volume_level = None;
                self.volume.waiting = false;
                self.volume_settle = None;
            } else if self.volume.until.is_none() && sound.and_then(|s| s.sink).map(|v| v.percent) == self.volume_level {
                // pw-dump reports the level sent: its own from now on.
                self.volume_level = None;
                self.volume_settle = None;
            }
        }
    }

    /// The selection back on a shown row, the session button on a drawn one.
    pub(super) fn fit_selection(&mut self, live: &Live) {
        let rows = shown(live, self);
        // A detail waiting for its first state holds the selection on its row, shown or not.
        let held = (self.selected == Row::Wifi && self.wifi.awaiting) || (self.selected == Row::Vpn && self.vpn.awaiting);
        if !held && !rows.contains(&self.selected) {
            // The selected row went. `self.selected as usize` is its index in `ROWS` (the variant's
            // number); the slices are the table from that row down, and up to it.
            let at = self.selected as usize;
            let below = ROWS[at..].iter().find(|s| rows.contains(&s.row));
            let above = ROWS[..at].iter().rev().find(|s| rows.contains(&s.row));
            if let Some(s) = below.or(above) {
                self.selected = s.row;
            }
        }
        let drawn = self.buttons(live);
        if !drawn.contains(&self.button)
            && let Some(b) = drawn.first()
        {
            self.button = *b;
        }
    }

    /// A list's detail closed: back on its row, from the top.
    pub(super) fn back_on(&mut self, row: Row) {
        self.selected = row;
        self.top = 0;
    }

    /// How many lines the window shows: the room the popup has under the bar, at least 3.
    pub(crate) fn visible(&self) -> usize {
        usize::from(self.room).max(3)
    }

    /// The selected line's index among `all` (the lines shown), if any.
    pub(in crate::panel) fn selected_line(&self, all: &[Line]) -> Option<usize> {
        let nets = if self.wifi.open { self.wifi.networks() } else { Vec::new() };
        let devices = if self.bt.open { self.bt.devices() } else { Vec::new() };
        let profiles = if self.vpn.open { self.vpn.listed() } else { Vec::new() };
        all.iter().position(|l| match *l {
            Line::Row(r) => r == self.selected,
            Line::Sink(i) => self.sinks.get(i).is_some_and(|s| Some(s.id) == self.sink),
            l @ (Line::Network(_) | Line::PortalLogin | Line::WifiMore | Line::Password) => self.wifi.is_selected(l, &nets),
            l @ (Line::BtHeader | Line::BtDevice(_)) => self.bt.is_selected(l, &devices),
            l @ (Line::VpnProfile(_) | Line::VpnMore) => self.vpn.is_selected(l, &profiles),
            Line::DndChoice(i) => i == self.dnd.selected,
            Line::BatteryButton => true,
            l @ Line::ShieldDevice(_) => self.shield.is_selected(l, self.shield.can_allow),
            _ => false,
        })
    }

    /// After a key: the window over the lines keeps the selection in view.
    pub(super) fn keep_in_view(&mut self, live: &Live) {
        let all = lines(live, self);
        let at = self.selected_line(&all);
        self.keep_visible(at, all.len());
    }

    /// The window over `len` lines keeps the selected line `at` in view; `at` noted (`kept_at`).
    pub(super) fn keep_visible(&mut self, at: Option<usize>, len: usize) {
        if let Some(at) = at {
            self.top = list::keep_visible(at, self.top, self.visible(), len);
        }
        self.kept_at = at;
    }
}
