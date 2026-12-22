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

use crate::list::Boxed;
use crate::shell::overlay::CloseReason;
use crate::shell::popup::{Anchor, Input, ModulePopup, PopupBody, PopupClose};

mod apply;
mod ask;
mod facts;
mod kind;
mod popup_ask;
mod step;
#[cfg(test)]
mod tests;
mod wanted;

#[cfg(test)]
pub(crate) use apply::refresh;
pub(crate) use apply::{Applier, settle};
pub(crate) use ask::OpenAsk;
pub(crate) use facts::Facts;
pub(crate) use kind::PopupKind;
pub(crate) use popup_ask::PopupAsk;
pub(crate) use step::Step;
use wanted::Wanted;

/// Steps one refresh may run: a seatbelt, worst case an ask and a close is seven.
pub(crate) const MAX_STEPS: usize = 8;

/// Rounds of refresh and answers one pass may run: the answers' owners may ask again (a resumed panel
/// repaints or closes), and that is applied in the pass, not the next.
pub(crate) const MAX_ROUNDS: usize = 3;

/// The surfaces that take the screen alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverlayKind {
    Launcher,
    Notes,
    Select,
    Pick,
}

/// What an ask is for, in an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    Popup(PopupKind),
    Overlay(OverlayKind),
}

/// A surface the host can close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    Popup,
    Overlay(OverlayKind),
}

/// The reason of a close, in the owner's own vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    Popup(PopupClose),
    Overlay(CloseReason),
}

/// Why an ask was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A later ask of the same pass took its place: the one that did.
    Superseded(Asked),
    /// A tooltip never replaces an ask of another kind waiting in the pass.
    Outranked,
    /// A tooltip gives way to an overlay.
    Overlay,
    /// The owner took the ask back at `Prepare` (a tooltip whose pointer left).
    Withdrawn,
    /// `Prepare` failed (no shell, no configured bar, no pool, no positioner): nothing was closed.
    Unavailable,
    /// The surface could not be created after the close.
    Failed,
    /// The refresh hit its step bound.
    Bound,
}

/// The one answer to an ask.
pub(crate) enum Answer {
    Opened(Asked),
    /// A popup's body comes back (an overlay has none): the owner drops it or reuses it.
    Refused {
        asked: Asked,
        why: Refusal,
        #[cfg_attr(not(test), expect(dead_code, reason = "the owners drop the body of a refusal; the tests read it"))]
        body: Option<PopupBody>,
    },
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
}

impl Host {
    /// Asks to open. An earlier ask of the pass still waiting is refused, `Superseded`, with its body;
    /// but a tooltip never takes the place of an ask that is not one: it is the tooltip that is
    /// refused, `Outranked`.
    pub(crate) fn ask_open(&mut self, ask: OpenAsk) {
        if ask.is_tooltip() && self.open.as_ref().is_some_and(|waiting| !waiting.is_tooltip()) {
            self.answers.push(refusal(ask, Refusal::Outranked));
            return;
        }
        self.refuse(Refusal::Superseded(ask.asked()));
        self.prepared = matches!(ask, OpenAsk::Overlay(_));
        self.open = Some(ask);
    }

    /// Asks to close what is shown of `what`; nothing happens if it is gone by then.
    pub(crate) fn ask_close(&mut self, what: Shown, why: Why) {
        self.close = Some((what, why, None));
    }

    /// Asks to close the popup of `kind`: dropped when the popup shown by then is another kind
    /// (a menu opened in between is not the owner's to close).
    pub(crate) fn close_popup(&mut self, kind: PopupKind, why: PopupClose) {
        self.close = Some((Shown::Popup, Why::Popup(why), Some(kind)));
    }

    /// Asks to paint the open popup of `kind`: the last rows of the pass are painted, once, and
    /// dropped when the popup shown by then is another kind.
    pub(crate) fn repaint(&mut self, kind: PopupKind, rows: Boxed) {
        self.rows = Some((kind, rows));
    }

    /// Whether an ask, a close or a repaint waits for the next refresh.
    pub(crate) fn has_asks(&self) -> bool {
        self.open.is_some() || self.close.is_some() || self.rows.is_some()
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
