//! The privacy indicators' wiring on the bar: the feed, the off-delay's timer and the popup.
//!
//! Never: let the popup own the timer, start a thread, a process or a command, or panic.
//! See: docs/features/privacy.md, docs/decisions.md ("The privacy popup lists apps and selects
//!   nothing")

use crate::features::privacy::Privacy;
use crate::features::privacy::RenderPopup;
use crate::keys::Key;
use crate::shell::host::OpenAsk;
use crate::shell::popup::{Anchor as PopupAnchor, Input, PopupBody, PopupClose};
use crate::wayland::App;
use std::time::Instant;

/// What the popup does after a change of what is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Follow {
    Refresh,
    Close,
    Nothing,
}

/// What the popup does after a change. `shown_empty` is true when every indicator is off (the
/// off-delay has already passed); `open` is true when the privacy popup is the open one. A popup
/// that is open follows what is shown, and closes once nothing is shown; a closed one is never
/// opened by a change.
pub(crate) fn after_change(shown_empty: bool, open: bool) -> Follow {
    match (open, shown_empty) {
        (false, _) => Follow::Nothing,
        (true, true) => Follow::Close,
        (true, false) => Follow::Refresh,
    }
}

/// What a change of what is shown asks of the root (`map_privacy`, startup/route/outs.rs).
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Out {
    /// The bar is redrawn after the pass, the open popup follows, the timer is synced, do-not-disturb
    /// hears whether a screen capture shows now (`sharing`), the hooks are told.
    Changed { follow: Follow, sharing: bool },
}

impl Privacy {
    /// What is shown changed (a message, a scan or the off-delay): the popup's follow and the
    /// screen's state, from the model and whether the privacy popup is the open one.
    pub(crate) fn changed(&self, popup_open: bool) -> Out {
        Out::Changed { follow: after_change(self.shown().is_empty(), popup_open), sharing: self.shown().screen.active() }
    }
}

impl App {
    /// The popup selects nothing: Escape closes it, and every other key does nothing.
    pub(crate) fn privacy_key(&mut self, k: Key) {
        if k == Key::Escape {
            self.popup_close(PopupClose::Escape);
        }
    }

    /// A left press on the module: toggles its popup under it (a second press closes it). With
    /// nothing shown there is nothing to list, so nothing opens.
    #[cold]
    pub(crate) fn privacy_toggle(&mut self, anchor: PopupAnchor) {
        if self.popup.privacy_shown() {
            self.popup_close(PopupClose::OutsideClick);
            return;
        }
        if self.bar.privacy.shown.is_empty() {
            return;
        }
        let rows = self.privacy.machine.render();
        self.popup.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Privacy, Input::Grab, rows));
    }

    /// The machine changed what is shown: the bar's view follows it (the bar is redrawn after the
    /// pass), and the answer says what the popup and the root do next.
    pub(crate) fn privacy_publish(&mut self) -> Out {
        self.bar.privacy = self.privacy.view();
        self.privacy.machine.changed(self.popup.privacy_shown())
    }

    /// The timer follows the earliest pending off, and there is none without one.
    pub(crate) fn privacy_timer_sync(&mut self) {
        let at = self.privacy.machine.deadline();
        self.privacy.sync_off(self.loop_handle.as_ref(), at, App::privacy_tick);
    }

    /// The timer fired (calloop callback; the loop dropped its source): what is due goes off. The
    /// dropped source is forgotten first, so that the sync afterwards arms a new one.
    pub(crate) fn privacy_tick(app: &mut App, now: Instant) {
        app.privacy.fired();
        if app.privacy.machine.due(now) {
            let out = app.privacy_publish();
            app.map_privacy(out);
        } else {
            app.privacy_timer_sync();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While open, the popup follows what is shown; once nothing is shown (the off-delay passed) it
    /// closes; closed, no change opens it.
    #[test]
    fn the_popup_closes_when_nothing_is_captured_after_the_delay() {
        assert_eq!(after_change(true, true), Follow::Close);
        assert_eq!(after_change(false, true), Follow::Refresh);
        assert_eq!(after_change(true, false), Follow::Nothing);
        assert_eq!(after_change(false, false), Follow::Nothing);
    }

    /// The leaf names what the root maps: the popup's follow and the screen's state, nothing else.
    #[test]
    fn a_change_names_the_follow_and_the_screen_state() {
        let model = Privacy::new(Vec::new());
        assert_eq!(model.changed(true), Out::Changed { follow: Follow::Close, sharing: false });
        assert_eq!(model.changed(false), Out::Changed { follow: Follow::Nothing, sharing: false });
    }
}
