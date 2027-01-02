//! The root's applier: the host's steps (`shell/host`) over the owners' own calls. The one place the
//! host meets the launcher, the notepad, the capture overlays, the popup and the keyboard.
//!
//! Never: an owner called outside a guard that closes that owner (`launcher_guarded`,
//! `notes_guarded`, `select_guarded`, `pick_guarded`, and `apply::refresh` around a close).

use super::*;
use crate::features::captures::{PickClose, SelectClose};
use crate::features::notify::panel_opened;
use crate::features::resources::resources_opened;
use crate::shell::guard::guarded;
use crate::shell::host::Host;
use crate::shell::host::apply::Applier;
use crate::shell::host::ask::OpenAsk;
use crate::shell::host::facts::Facts;
use crate::shell::host::refusal::Refusal;
use crate::shell::host::types::{Answer, Asked, Shown, Why};
use crate::shell::overlay::CloseReason;
use alpheus_base::log::write as log;
use alpheus_timer::focus::Change;
use alpheus_vocab::popup::overlay_kind::OverlayKind;
use alpheus_vocab::popup::popup_kind::PopupKind;

/// A popup's close reason, whoever asked.
fn popup_why(why: Why) -> PopupClose {
    match why {
        Why::Popup(w) => w,
        Why::Overlay(_) => PopupClose::Replaced,
    }
}

/// Whether a refused ask of `m` leaves nothing to undo: the notification panel builds nothing
/// before it opens, and an ask of its own kind that replaced it holds the state now.
pub(super) fn nothing_to_undo(why: Refusal, m: ModulePopup) -> bool {
    m == ModulePopup::Panel || matches!(why, Refusal::Superseded(Asked::Popup(PopupKind::Module(by))) if by == m)
}

/// An overlay's close reason, whoever asked.
fn overlay_why(why: Why) -> CloseReason {
    match why {
        Why::Overlay(r) => r,
        Why::Popup(_) => CloseReason::Replaced,
    }
}

impl App {
    /// Hands each answer to the owner that reads its own (the popups, the tooltip) and returns the
    /// rest, which the facade below reads at once. Each owner's call is guarded: a panic costs that
    /// answer. One `match` on what was asked; an arm is what its owner starts once it shows, or
    /// undoes when it was refused (a popup's body is dropped with the refusal). The panel marks its
    /// notifications read only here (a refused open leaves the count on the bell); the media log is
    /// a fixed word: the track and the player are the user's.
    #[cold]
    pub(crate) fn route_answers(&mut self) -> Vec<Answer> {
        let mut rest = Vec::new();
        for answer in self.popup.host_mut().take_answers() {
            let mut left = None;
            let _ = guarded("host answer", || match answer {
                Answer::Opened(Asked::Popup(PopupKind::Menu)) => log("menu shown"),
                Answer::Opened(Asked::Popup(PopupKind::Tooltip)) => log("tooltip shown"),
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Calendar))) => self.calendar.opened(),
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Quick))) => {
                    if let Some(resumed) = self.quick.opened(&mut self.popup) {
                        let out = guarded("host quick action", || self.quick_action(resumed)).unwrap_or_default();
                        self.quick_bt_sync();
                        self.map_quick(out);
                        self.quick.synced(&self.popup);
                        // A `failed` shown at open expires after its 4 s: the timer follows the view.
                        self.quick.timer_sync(&self.popup, self.loop_handle.as_ref());
                    }
                }
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Media))) => {
                    self.mpris_do(|m, out| m.popup_opened(out));
                    self.media_timer_sync();
                    log("media popup shown");
                }
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Panel))) => {
                    self.notify_act(|n| n.center_mut().mark_read());
                    self.mpris_do(|m, out| m.popup_opened(out));
                    self.media_timer_sync();
                    panel_opened(&self.popup);
                }
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Power))) => {
                    self.power.opened(self.popup.opened_by_verb(), Instant::now());
                }
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Privacy))) => log("privacy popup shown"),
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Resources))) => resources_opened(&self.bar.config.resources),
                Answer::Opened(Asked::Popup(PopupKind::Module(ModulePopup::Timer))) => {
                    self.timer.opened(self.popup.opened_by_verb());
                    self.timer_do(Change::Seen, None);
                    self.timer_refresh();
                    self.timer.sync(self.loop_handle.as_ref(), self.popup.timer_shown());
                }
                Answer::Refused { asked: Asked::Popup(PopupKind::Module(ModulePopup::Quick)), why, .. } => {
                    if self.quick.refused(why) {
                        let out = self.quick_closed();
                        self.map_quick(out);
                    }
                }
                Answer::Refused { asked: Asked::Popup(PopupKind::Module(m)), why, .. } if !nothing_to_undo(why, m) => self.module_closed(m),
                Answer::Refused { asked: Asked::Popup(PopupKind::Tooltip), .. } => self.menu.tooltip_refused(&self.popup),
                // A menu a later ask replaced is that ask's to end; the others leave nothing started.
                Answer::Refused { asked: Asked::Popup(PopupKind::Menu), why, .. } if !matches!(why, Refusal::Superseded(_)) => {
                    self.menu_end();
                    log("tray: the menu could not open");
                }
                Answer::Refused { asked: Asked::Popup(_), .. } => {}
                other => left = Some(other),
            });
            rest.extend(left);
        }
        rest
    }

    /// The facade of the callers that need the answer at once (`// facade:`): asks, refreshes, and
    /// says whether it opened. The overlays' owners (the launcher's reply to a waiting client, the
    /// notepad, the selector, the picker) open their surface on the answer.
    // facade:
    pub(crate) fn ask_open_now(&mut self, ask: OpenAsk) -> bool {
        self.popup.host_mut().ask_open(ask);
        let opened = crate::shell::host::settle(self, App::route_answers).iter().any(|a| matches!(a, Answer::Opened(_)));
        // The owner opens its overlay now: the keyboard follows it in the next settle.
        self.popup.host_mut().touch();
        opened
    }
}

impl Applier for App {
    fn host(&mut self) -> &mut Host {
        self.popup.host_mut()
    }

    fn facts(&self) -> Facts {
        let popup = self.popup.body().map(|b| (crate::shell::host::kind::popup_kind(b), self.popup.grabbing()));
        Facts::new(popup, self.launcher_is_open(), self.notes_is_open(), self.select.is_open(), self.pick.is_open())
    }

    fn prepare(&mut self) -> Result<(), Refusal> {
        let Some(OpenAsk::Popup(p)) = self.popup.host().current() else { return Ok(()) };
        // A tooltip is for the pointer that is still on its target: when it left since the ask, the
        // ask is withdrawn (nothing was closed).
        if p.kind() == PopupKind::Tooltip && self.hover.target().is_none() {
            return Err(Refusal::Withdrawn);
        }
        let (anchor, cells, input) = (p.anchor().clone(), p.cells(), p.input());
        let prepared = self.popup_prepare(&anchor, cells, input);
        let made = prepared.is_some();
        self.popup.set_prepared(prepared);
        if made { Ok(()) } else { Err(Refusal::Unavailable) }
    }

    fn unprepare(&mut self) {
        let _ = self.popup.take_prepared();
    }

    fn close(&mut self, target: Shown, why: Why) {
        match target {
            Shown::Popup => self.popup_close(popup_why(why)),
            Shown::Overlay(OverlayKind::Launcher) => {
                self.launcher_guarded("popup", |app| app.launcher_close(overlay_why(why)));
            }
            Shown::Overlay(OverlayKind::Notes) => {
                self.notes_guarded("popup", |app| app.notes_close(overlay_why(why)));
            }
            Shown::Overlay(OverlayKind::Select) => {
                let reason = if overlay_why(why) == CloseReason::Replaced { SelectClose::Replaced } else { SelectClose::Cancelled };
                self.select_guarded("popup", |app| app.select.close(reason));
            }
            Shown::Overlay(OverlayKind::Pick) => {
                let reason = if overlay_why(why) == CloseReason::Replaced { PickClose::Replaced } else { PickClose::Cancelled };
                self.pick_guarded("popup", |app| app.pick.close(reason));
            }
        }
    }

    fn fail(&mut self, target: Shown) {
        // An overlay's own guard already ran its fail path; a popup that panicked mid-close is
        // dropped whole. The keyboard follows the facts, in the next step.
        if target == Shown::Popup {
            // A panic in the owner's flush leaves its body shown: the owner still hears `closed`
            // (the quick panel's taps and sound scope), itself guarded.
            let kind = self.popup.body().and_then(PopupBody::module_popup);
            let _ = self.popup.take();
            self.menu.tooltip_owner = None;
            if let Some(m) = kind {
                let _ = guarded("host closed", || self.module_closed(m));
            }
        }
    }

    fn open(&mut self) -> Result<(), Refusal> {
        // An overlay's owner opens it once the host answered; only a popup is made here.
        let Some(OpenAsk::Popup(ask)) = self.popup.host().current() else { return Ok(()) };
        let (anchor, cells) = (ask.anchor().clone(), ask.cells());
        let Some(prepared) = self.popup.take_prepared() else { return Err(Refusal::Failed) };
        let qh = self.qh.clone();
        if self.popup_show(&qh, prepared, anchor, cells) { Ok(()) } else { Err(Refusal::Failed) }
    }

    fn keyboard(&mut self, wanted: bool) {
        if self.popup.keyboard_mut().set_wanted(wanted) {
            let qh = self.qh.clone();
            self.keyboard_acquire(&qh);
        }
    }

    fn paint(&mut self, rows: Boxed) {
        self.popup_paint(rows);
    }
}
