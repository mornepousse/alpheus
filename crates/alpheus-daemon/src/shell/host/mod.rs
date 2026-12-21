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
//!
//! See: docs/superpowers/specs/2026-12-21-features-as-leaves.md ("The popup and overlay host").

use crate::list::Boxed;
use crate::shell::overlay::CloseReason;
use crate::shell::popup::{Anchor, Input, ModulePopup, PopupBody, PopupClose};

pub(crate) mod apply;
mod step;
#[cfg(test)]
mod tests;

pub(crate) use apply::{Applier, refresh};
pub(crate) use step::Step;

/// Steps one refresh may run: a seatbelt, worst case an ask and a close is seven.
pub(crate) const MAX_STEPS: usize = 8;

/// What a popup is, for the rules between kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopupKind {
    Module(ModulePopup),
    Menu,
    Tooltip,
}

impl PopupKind {
    /// The kind of a body.
    pub(crate) fn of(body: &PopupBody) -> PopupKind {
        match (body.module_popup(), body) {
            (Some(m), _) => PopupKind::Module(m),
            (None, PopupBody::Tooltip(_)) => PopupKind::Tooltip,
            (None, _) => PopupKind::Menu,
        }
    }

    /// Whether it takes a grab (and so the keyboard): everything but a tooltip.
    pub(crate) fn grabs(self) -> bool {
        self != PopupKind::Tooltip
    }
}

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

/// What is shown right now, read from the owners at each step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Facts {
    /// The open popup and whether it grabs.
    pub popup: Option<(PopupKind, bool)>,
    pub launcher: bool,
    pub notes: bool,
    pub select: bool,
    pub pick: bool,
}

impl Facts {
    pub(crate) fn shows(&self, what: Shown) -> bool {
        match what {
            Shown::Popup => self.popup.is_some(),
            Shown::Overlay(o) => self.overlay(o),
        }
    }

    pub(crate) fn overlay(&self, o: OverlayKind) -> bool {
        match o {
            OverlayKind::Launcher => self.launcher,
            OverlayKind::Notes => self.notes,
            OverlayKind::Select => self.select,
            OverlayKind::Pick => self.pick,
        }
    }

    /// The overlays shown, in a fixed order.
    pub(crate) fn overlays(&self) -> impl Iterator<Item = OverlayKind> + '_ {
        [OverlayKind::Launcher, OverlayKind::Notes, OverlayKind::Select, OverlayKind::Pick].into_iter().filter(|&o| self.overlay(o))
    }

    /// Whether something wants the keyboard: an overlay or a grabbing popup.
    pub(crate) fn wants_keyboard(&self) -> bool {
        self.overlays().next().is_some() || self.popup.is_some_and(|(_, grabs)| grabs)
    }
}

/// An ask to open a popup: the owner built the body and its size, as it always did.
pub(crate) struct PopupAsk {
    pub(crate) kind: PopupKind,
    pub(crate) anchor: Anchor,
    /// Columns and rows of cells.
    pub(crate) cells: (u16, u16),
    pub(crate) input: Input,
    /// Taken by the applier once the popup exists (`Host::take_body`); until then the ask can still
    /// be refused with it.
    body: Option<PopupBody>,
}

impl PopupAsk {
    pub(crate) fn new(kind: PopupKind, anchor: Anchor, cells: (u16, u16), input: Input, body: PopupBody) -> Self {
        PopupAsk { kind, anchor, cells, input, body: Some(body) }
    }
}

/// What may be asked: a popup, with its body, or an overlay (which its owner then opens itself,
/// answered `Opened` once what it excludes is closed).
pub(crate) enum OpenAsk {
    Popup(PopupAsk),
    Overlay(OverlayKind),
}

impl OpenAsk {
    pub(crate) fn asked(&self) -> Asked {
        match self {
            OpenAsk::Popup(p) => Asked::Popup(p.kind),
            OpenAsk::Overlay(o) => Asked::Overlay(*o),
        }
    }
}

/// Why an ask was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A later ask of the same pass took its place.
    Superseded,
    /// A tooltip gives way to an overlay.
    Overlay,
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
        body: Option<PopupBody>,
    },
}

/// Who wants the keyboard, as the host last asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Wanted {
    #[default]
    No,
    /// The launcher alone: its close keeps the keyboard (docs/decisions.md, "The launcher keeps its
    /// keyboard after a close").
    LauncherOnly,
    Other,
}

impl Wanted {
    pub(crate) fn of(facts: &Facts) -> Wanted {
        let popup_grabs = facts.popup.is_some_and(|(_, grabs)| grabs);
        match (facts.wants_keyboard(), facts.launcher && !facts.notes && !facts.select && !facts.pick && !popup_grabs) {
            (false, _) => Wanted::No,
            (true, true) => Wanted::LauncherOnly,
            (true, false) => Wanted::Other,
        }
    }
}

/// The asks of a loop pass, one slot each: the last open ask wins, a repaint replaces a repaint.
#[derive(Default)]
pub(crate) struct Host {
    open: Option<OpenAsk>,
    /// `Prepare` ran and succeeded for `open` (an overlay needs none).
    prepared: bool,
    close: Option<(Shown, Why)>,
    rows: Option<Boxed>,
    answers: Vec<Answer>,
    wanted: Wanted,
}

impl Host {
    /// Asks to open. An earlier ask of the pass still waiting is refused, `Superseded`, with its body.
    pub(crate) fn ask_open(&mut self, ask: OpenAsk) {
        self.refuse(Refusal::Superseded);
        self.prepared = matches!(ask, OpenAsk::Overlay(_));
        self.open = Some(ask);
    }

    /// Asks to close what is shown of `what`; nothing happens if it is gone by then.
    pub(crate) fn ask_close(&mut self, what: Shown, why: Why) {
        self.close = Some((what, why));
    }

    /// Asks to paint the open popup: the last rows of the pass are painted, once.
    pub(crate) fn repaint(&mut self, rows: Boxed) {
        self.rows = Some(rows);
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
    pub(crate) fn prepared(&self) -> bool {
        self.prepared
    }

    /// The body of the popup ask being applied, for the popup that now exists.
    pub(crate) fn take_body(&mut self) -> Option<PopupBody> {
        match self.open.as_mut()? {
            OpenAsk::Popup(p) => p.body.take(),
            OpenAsk::Overlay(_) => None,
        }
    }

    /// Answers the waiting ask `Refused`, with what is left of its body.
    fn refuse(&mut self, why: Refusal) {
        let Some(ask) = self.open.take() else { return };
        let asked = ask.asked();
        let body = match ask {
            OpenAsk::Popup(p) => p.body,
            OpenAsk::Overlay(_) => None,
        };
        self.answers.push(Answer::Refused { asked, why, body });
    }

    /// Answers the waiting ask `Opened`.
    fn open_done(&mut self) {
        if let Some(ask) = self.open.take() {
            self.answers.push(Answer::Opened(ask.asked()));
        }
    }

    /// The ask a bound cut short is refused, and the slots that could paint or open are dropped:
    /// only closes and the keyboard still run.
    pub(crate) fn abandon(&mut self) {
        self.refuse(Refusal::Bound);
        self.rows = None;
    }
}
