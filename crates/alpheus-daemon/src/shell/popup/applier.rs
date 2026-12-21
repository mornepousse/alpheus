//! The root's applier: the host's steps (`shell/host`) over the owners' own calls. The one place the
//! host meets the launcher, the notepad, the capture overlays, the popup and the keyboard.
//!
//! Never: an owner called outside a guard that closes that owner (`launcher_guarded`,
//! `notes_guarded`, `select_guarded`, `pick_guarded`, and `apply::refresh` around a close).

use super::*;
use crate::features::captures::{PickClose, SelectClose};
use crate::shell::host::{Applier, Facts, Host, OpenAsk, OverlayKind, PopupKind, Refusal, Shown, Why};
use crate::shell::overlay::CloseReason;

/// A popup's close reason, whoever asked.
fn popup_why(why: Why) -> PopupClose {
    match why {
        Why::Popup(w) => w,
        Why::Overlay(_) => PopupClose::Replaced,
    }
}

/// An overlay's close reason, whoever asked.
fn overlay_why(why: Why) -> CloseReason {
    match why {
        Why::Overlay(r) => r,
        Why::Popup(_) => CloseReason::Replaced,
    }
}

impl Applier for App {
    fn host(&mut self) -> &mut Host {
        self.popup.host_mut()
    }

    fn facts(&self) -> Facts {
        let popup = self.popup.body().map(|b| (PopupKind::of(b), self.popup.grabbing()));
        Facts::new(popup, self.launcher_is_open(), self.notes_is_open(), self.select.is_open(), self.pick.is_open())
    }

    fn prepare(&mut self) -> Result<(), Refusal> {
        let Some(OpenAsk::Popup(p)) = self.popup.host().current() else { return Ok(()) };
        let (anchor, cells, input) = (p.anchor().clone(), p.cells(), p.input());
        let prepared = self.popup_prepare(&anchor, cells, input);
        let made = prepared.is_some();
        self.popup.set_prepared(prepared);
        if made { Ok(()) } else { Err(Refusal::Unavailable) }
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
                self.select_guarded("popup", |app| app.select_close(reason));
            }
            Shown::Overlay(OverlayKind::Pick) => {
                let reason = if overlay_why(why) == CloseReason::Replaced { PickClose::Replaced } else { PickClose::Cancelled };
                self.pick_guarded("popup", |app| app.pick_close(reason));
            }
        }
    }

    fn fail(&mut self, target: Shown) {
        // An overlay's own guard already ran its fail path; a popup that panicked mid-close is
        // dropped whole, and the keyboard goes back if nothing else wants it.
        if target == Shown::Popup {
            let _ = self.popup.take();
            self.menu.tooltip_owner = None;
        }
        self.keyboard_release();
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
