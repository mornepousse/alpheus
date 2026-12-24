//! The popup and overlay host: what is asked in a loop pass, applied in order by the refresh that
//! ends it.
//!
//! A state machine with no Wayland object: what is shown is read each pass (`Facts`, from the
//! owners that hold it), the host keeps only the asks of the pass. An ask to open is `Prepare`d
//! (every part that can fail, with nothing torn down), then the surfaces it excludes are closed,
//! then it opens, and its owner is answered once, with its body when it was refused. The keyboard's
//! request and the popup's repaint are derived: one request per change of the facts, one paint per
//! pass. `refresh` runs the steps through an `Applier`; the root's applier is `app.rs`.
//!
//! Never:
//! - tear something down before `Prepare` succeeded (a refused open closes nothing);
//! - answer an ask twice, or drop it without an answer (a superseded one is refused with its body);
//! - keep a fact: the owners hold what is shown;
//! - run an owner's call unguarded (`apply::refresh`).

use crate::shell::overlay::CloseReason;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_vocab::popup::anchor::Anchor;

mod apply;
mod ask;
mod facts;
mod kind;
mod popup_ask;
mod refusal;
mod step;
#[cfg(test)]
mod tests;
mod types;
mod wanted;

use alpheus_vocab::popup::overlay_kind::OverlayKind;
use alpheus_vocab::popup::popup_kind::PopupKind;
#[cfg(test)]
pub(crate) use apply::refresh;
pub(crate) use apply::{Applier, settle};
pub(crate) use ask::OpenAsk;
pub(crate) use facts::Facts;
pub(crate) use kind::popup_kind;
pub(crate) use popup_ask::PopupAsk;
pub(crate) use refusal::Refusal;
pub(crate) use step::Step;
pub(crate) use types::{Answer, Asked, Shown, Why};
use wanted::Wanted;

/// Steps one refresh may run: a seatbelt, worst case an ask and a close is seven.
pub(crate) const MAX_STEPS: usize = 8;

/// Rounds of refresh and answers one pass may run: the answers' owners may ask again (a resumed panel
/// repaints or closes), and that is applied in the pass, not the next.
pub(crate) const MAX_ROUNDS: usize = 3;

/// The asks of a loop pass, one slot each: the last open ask wins, a repaint replaces a repaint.
#[derive(Default)]
pub(crate) struct Host {
    open: Option<OpenAsk>,
    /// `Prepare` ran and succeeded for `open` (an overlay needs none).
    prepared: bool,
    /// What to close, and for a popup the kind the owner meant (None: whichever is shown).
    close: Option<(Shown, Why, Option<PopupKind>)>,
    /// The rows to paint, with the kind of popup they are for.
    rows: Option<(PopupKind, Boxed)>,
    answers: Vec<Answer>,
    wanted: Wanted,
    /// Something may need a step: an ask, a close, a repaint, or what is shown changed. `settle`
    /// runs nothing without it, so a pass that changed no surface never touches the host's code.
    dirty: bool,
}

/// `ask` refused, with what is left of its body.
fn refusal(ask: OpenAsk, why: Refusal) -> Answer {
    let asked = ask.asked();
    let body = match ask {
        OpenAsk::Popup(p) => p.into_body(),
        OpenAsk::Overlay(_) => None,
    };
    Answer::Refused { asked, why, body }
}

impl Host {
    /// Asks to open. An earlier ask of the pass still waiting is refused, `Superseded`, with its body;
    /// but a tooltip never takes the place of an ask that is not one: it is the tooltip that is
    /// refused, `Outranked`.
    pub(crate) fn ask_open(&mut self, ask: OpenAsk) {
        self.dirty = true;
        if ask.is_tooltip() && self.open.as_ref().is_some_and(|waiting| !waiting.is_tooltip()) {
            self.answers.push(refusal(ask, Refusal::Outranked));
            return;
        }
        self.refuse(Refusal::Superseded(ask.asked()));
        self.prepared = matches!(ask, OpenAsk::Overlay(_));
        self.open = Some(ask);
    }

    /// Asks to close what is shown of `what`; nothing happens if it is gone by then.
    #[cfg_attr(not(test), expect(dead_code, reason = "the tests close overlays by it; the owners close a popup by its kind"))]
    pub(crate) fn ask_close(&mut self, what: Shown, why: Why) {
        self.dirty = true;
        self.close = Some((what, why, None));
    }

    /// Asks to close the popup of `kind`: dropped when the popup shown by then is another kind
    /// (a menu opened in between is not the owner's to close).
    pub(crate) fn close_popup(&mut self, kind: PopupKind, why: PopupClose) {
        self.dirty = true;
        self.close = Some((Shown::Popup, Why::Popup(why), Some(kind)));
    }

    /// Asks to paint the open popup of `kind`: the last rows of the pass are painted, once, and
    /// dropped when the popup shown by then is another kind.
    pub(crate) fn repaint(&mut self, kind: PopupKind, rows: Boxed) {
        self.dirty = true;
        self.rows = Some((kind, rows));
    }

    /// What is shown changed (a popup or an overlay came or went): the keyboard's request may too.
    pub(crate) fn touch(&mut self) {
        self.dirty = true;
    }

    /// Whether anything asked or changed since the last time it was taken; clears it.
    pub(crate) fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Whether who wants the keyboard is not what the host last asked for: the safety net of an
    /// owner that changed what is shown without `touch`. Five bools, no allocation.
    pub(crate) fn keyboard_stale(&self, facts: &Facts) -> bool {
        Wanted::of(facts) != self.wanted
    }

    /// What a refresh itself changed is settled in it: only what the owners do after it counts.
    pub(crate) fn calm(&mut self) {
        self.dirty = false;
    }

    /// Whether a popup of `kind` waits to be opened in this pass (a verb pressed twice at once
    /// reaches the daemon before the first is shown).
    pub(crate) fn is_asking(&self, kind: PopupKind) -> bool {
        matches!(&self.open, Some(OpenAsk::Popup(p)) if p.kind() == kind)
    }

    /// The answers since the last call, in order.
    pub(crate) fn take_answers(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.answers)
    }

    /// The ask being applied.
    pub(crate) fn current(&self) -> Option<&OpenAsk> {
        self.open.as_ref()
    }

    /// Whether `Prepare` succeeded for the ask being applied.
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the tests of the order of an open"))]
    pub(crate) fn prepared(&self) -> bool {
        self.prepared
    }

    /// The body of the popup ask being applied, for the popup that now exists.
    pub(crate) fn take_body(&mut self) -> Option<PopupBody> {
        match self.open.as_mut()? {
            OpenAsk::Popup(p) => p.take_body(),
            OpenAsk::Overlay(_) => None,
        }
    }

    /// Answers the waiting ask `Refused`, with what is left of its body.
    fn refuse(&mut self, why: Refusal) {
        let Some(ask) = self.open.take() else { return };
        self.answers.push(refusal(ask, why));
    }

    /// Answers the waiting ask `Opened`.
    fn open_done(&mut self) {
        let Some(ask) = self.open.take() else { return };
        self.answers.push(Answer::Opened(ask.asked()));
        // The first rows the owner asked with are painted once the popup exists.
        if let OpenAsk::Popup(p) = ask {
            let kind = p.kind();
            self.rows = p.into_paint().map(|rows| (kind, rows)).or(self.rows.take());
        }
    }

    /// The ask a bound cut short is refused, and the slots that could paint or open are dropped:
    /// only closes and the keyboard still run.
    pub(crate) fn abandon(&mut self) {
        self.refuse(Refusal::Bound);
        self.rows = None;
    }
}
