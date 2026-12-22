//! The notification panel's wiring: opening it from the bell, carrying out what a key or a press
//! asks for, and repainting it after each change.
//!
//! Never:
//! - mark the history read before the popup has opened (a guardrail,
//!   `the_panel_marks_read_only_after_it_opened`, reads `panel_toggle`);
//! - leave the card's Seeked rule and one-second tick running once the panel has closed (a
//!   guardrail, `the_quick_panel_lets_go_of_the_sound_and_its_timer_whatever_closes_it`, reads the
//!   `closed` entry of `OPS`);
//! - panic: the guardrail `the_notification_server_has_no_panicking_path` reads this file's
//!   production code for the three forms that stop the program on a bad value;
//! - start a thread or run a command: this file only asks the notification server and the players,
//!   through `notify_act` and `mpris_do`.
//!
//! See: docs/features/notifications.md.

use crate::features::media::MediaAction;
use crate::features::media::Players;
use crate::features::notify::Center;
use crate::features::notify::panel::{self, Panel, PanelAction};
use crate::features::tray::{mpris_of, notifications_of};
use crate::keys::Key;
use crate::log::write as log;
use crate::session_bus::mpris::Mpris;
use crate::shell::host::OpenAsk;
use crate::shell::popup::{Anchor as PopupAnchor, Input, PopupBody, PopupClose, PopupPointer, Popups, popup_room};
use crate::wayland::App;
use std::time::Instant;

/// The panel is open (answered `Opened`): the log says its entries and whether the card heads it.
pub(crate) fn panel_opened(popup: &Popups) {
    if let Some(p) = popup.panel() {
        log(&format!("panel shown (entries: {}, card: {})", p.entries, if p.card() { "yes" } else { "no" }));
    }
}

impl App {
    /// Left press on the bell: toggles the panel under it (a second click closes it). Opening marks
    /// everything read, once the popup is up; the card's Seeked rule and tick start as the
    /// media popup's do.
    #[cold]
    pub(crate) fn panel_toggle(&mut self, anchor: PopupAnchor) {
        if self.popup.panel().is_some() {
            self.popup_close(PopupClose::OutsideClick);
            return;
        }
        let Some(i) = self.surfaces.iter().position(|s| s.name == anchor.output) else { return };
        let room = popup_room(&self.surfaces[i], &self.outputs, self.bar.config.height).1.saturating_sub(1);
        let now = Instant::now();
        let built = {
            let App { tray, link, .. } = &*self;
            let players = mpris_of(tray.conn(), link.session.as_ref()).map(Mpris::players);
            notifications_of(tray.conn(), link.session.as_ref()).map(|n| {
                let mut p = Panel::new(n.center(), players, room);
                panel::scroll_into_view(&mut p, n.center(), players);
                let rows = panel::rows(n.center(), players, &p, now, crate::session_bus::notifications::minute_now());
                let card = panel::items(n.center(), players).first() == Some(&panel::Item::Card);
                (p, rows, card)
            })
        };
        // No consumer (no session bus): nothing to show.
        let Some((mut p, rows, card)) = built else { return };
        p.set_card(card);
        self.popup.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Panel(p), Input::Grab, rows));
    }

    /// `f` on the open panel, the notifications center and the players; Nothing when the panel or the
    /// consumer is missing.
    pub(crate) fn panel_with(&mut self, f: impl FnOnce(&mut Panel, &Center, Option<&Players>) -> PanelAction) -> PanelAction {
        let App { tray, link, popup, .. } = self;
        let players = mpris_of(tray.conn(), link.session.as_ref()).map(Mpris::players);
        match (notifications_of(tray.conn(), link.session.as_ref()), popup.body_mut()) {
            (Some(n), Some(PopupBody::Panel(p))) => f(p, n.center(), players),
            _ => PanelAction::Nothing,
        }
    }

    /// A panel action: the card's go as the media popup's; the notifications' through `notify_act`
    /// (signals sent, the bell and the bubbles follow, the panel repainted).
    pub(crate) fn panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::Nothing => {}
            PanelAction::Redraw => self.panel_refresh(),
            PanelAction::Close => self.popup_close(PopupClose::Escape),
            PanelAction::Media(m) => match m {
                MediaAction::Nothing => {}
                MediaAction::Redraw => self.panel_refresh(),
                MediaAction::Close => self.popup_close(PopupClose::Escape),
                MediaAction::Control(c) => {
                    self.mpris_do(|m, out| m.control(out, c));
                    self.panel_refresh();
                }
                MediaAction::Pin(name) => {
                    self.media_pin(&name);
                    self.panel_refresh();
                }
            },
            PanelAction::Invoke(id, revision, _) => self.notify_activate(id, revision),
            PanelAction::Remove(id) => {
                self.notify_act(|n| n.center_mut().remove(id));
                log("panel: entry removed");
            }
            // The one path: persisted, given to the server, then (notify_act) the bubbles and
            // this panel follow.
            PanelAction::ToggleDnd => {
                let on = !self.dnd.on();
                self.set_dnd(on);
                log(&format!("panel: do not disturb {}", if on { "on" } else { "off" }));
            }
            PanelAction::Clear => {
                self.clear_notifications();
                log("panel: cleared");
            }
        }
    }

    /// After anything that may change what the panel shows (a host's output, a tick, a key, a
    /// notification action): whatever arrived is marked read while it shows, the window
    /// follows the selection, the rows are rebuilt and painted (`Popups::draw` commits nothing when they
    /// did not change), and the card's tick re-synced. The consumer gone (its bus closed): the panel
    /// closes.
    pub(crate) fn panel_refresh(&mut self) {
        if !self.popup.panel().is_some() {
            return;
        }
        if notifications_of(self.tray.conn(), self.link.session.as_ref()).is_some_and(|n| n.center().view(n.held()).unread > 0) {
            self.notify_do(|n| n.center_mut().mark_read());
        }
        let now = Instant::now();
        let built = {
            let App { tray, link, popup, .. } = &mut *self;
            let players = mpris_of(tray.conn(), link.session.as_ref()).map(Mpris::players);
            match (notifications_of(tray.conn(), link.session.as_ref()), popup.body_mut()) {
                (Some(n), Some(PopupBody::Panel(p))) => {
                    panel::scroll_into_view(p, n.center(), players);
                    let before = p.entries;
                    p.entries = n.center().history().count();
                    Some((panel::rows(n.center(), players, p, now, crate::session_bus::notifications::minute_now()), before, p.entries))
                }
                _ => None,
            }
        };
        let Some((rows, before, after)) = built else {
            self.popup_close(PopupClose::ItemGone);
            return;
        };
        if before != after {
            log(&format!("panel: entries {after}"));
        }
        self.popup_paint(rows);
        self.media_timer_sync();
    }

    /// ↑ ↓ Home End, Enter, Delete, Escape; the card's keys on the card.
    pub(crate) fn panel_key(&mut self, k: Key) {
        let action = self.panel_with(|p, center, players| panel::key(p, center, players, k));
        self.panel_action(action);
    }

    /// A press acts on its row; the wheel moves the selection, a notch a row, one repaint.
    pub(crate) fn panel_pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) {
        match (kind, cell) {
            (PopupPointer::Press(b), Some(c)) => {
                let action = self.panel_with(|p, center, players| panel::press(p, center, players, c, b));
                self.panel_action(action);
            }
            (PopupPointer::Motion, Some(c)) => {
                let action = self.panel_with(|p, center, players| panel::hover(p, center, players, c));
                self.panel_action(action);
            }
            (PopupPointer::Scroll(steps), _) => {
                let action = self.panel_with(|p, center, players| panel::scroll(p, center, players, steps));
                self.panel_action(action);
            }
            _ => {}
        }
    }
}
