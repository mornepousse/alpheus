//! The host's steps: what `next_step` yields over the facts and the asks.
//!
//! It also has what `settled` does with how each step went.

use super::*;

/// One thing for the applier to do. An ask to open is `Prepare`, the `Close`s it needs, `Open`;
/// then the keyboard's request and the paint, which follow the facts.
#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    /// Every fallible part of opening the ask being applied, with nothing torn down.
    Prepare,
    /// The owner's flush, the drop, the owner's `closed`, in that order.
    Close { target: Shown, why: Why },
    /// The surface of the ask being applied, from what `Prepare` made.
    Open,
    /// Whether the keyboard is wanted, when that changed.
    Keyboard(bool),
    /// The rows of the pass, once.
    Paint(Boxed),
}

impl Host {
    /// The next step, from the facts now and the asks; None when the pass is settled. A close asked
    /// of what is gone is dropped, an ask that cannot be applied is answered here.
    pub(crate) fn next_step(&mut self, facts: &Facts) -> Option<Step> {
        self.close_step(facts).or_else(|| self.open_step(facts)).or_else(|| self.keyboard_step(facts)).or_else(|| self.paint_step(facts))
    }

    /// How a step went: `Err` refuses the ask being applied (`Prepare`, `Open`).
    pub(crate) fn settled(&mut self, step: &Step, done: Result<(), Refusal>) {
        match (step, done) {
            (Step::Prepare, Ok(())) => self.prepared = true,
            (Step::Prepare | Step::Open, Err(why)) => self.refuse(why),
            (Step::Open, Ok(())) => self.open_done(),
            (Step::Close { .. } | Step::Keyboard(_) | Step::Paint(_), _) => {}
        }
    }

    fn close_step(&mut self, facts: &Facts) -> Option<Step> {
        let (target, why, kind) = self.close.take()?;
        let meant = kind.is_none_or(|k| facts.popup().is_some_and(|(shown, _)| shown == k));
        (facts.shows(target) && meant).then_some(Step::Close { target, why })
    }

    fn open_step(&mut self, facts: &Facts) -> Option<Step> {
        let ask = self.open.as_ref()?;
        if let OpenAsk::Popup(p) = ask
            && p.kind() == PopupKind::Tooltip
            && facts.overlays().next().is_some()
        {
            self.refuse(Refusal::Overlay); // gives way, closing nothing
            return None;
        }
        if !self.prepared {
            return Some(Step::Prepare);
        }
        Some(match excluded(ask, facts) {
            Some((target, why)) => Step::Close { target, why },
            None => Step::Open,
        })
    }

    /// The request, once per change of what wants the keyboard. The launcher's close alone is no
    /// request: the keyboard stays bound (docs/decisions.md, "The launcher keeps its keyboard after a
    /// close").
    fn keyboard_step(&mut self, facts: &Facts) -> Option<Step> {
        let now = Wanted::of(facts);
        match (std::mem::replace(&mut self.wanted, now), now) {
            (before, after) if before == after => None,
            (Wanted::LauncherOnly, Wanted::No) => None,
            (_, Wanted::No) => Some(Step::Keyboard(false)),
            (_, _) => Some(Step::Keyboard(true)),
        }
    }

    /// The last rows of the pass, if a popup is still there to paint them.
    fn paint_step(&mut self, facts: &Facts) -> Option<Step> {
        let (kind, rows) = self.rows.take()?;
        facts.popup().is_some_and(|(shown, _)| shown == kind).then_some(Step::Paint(rows))
    }
}

/// The first shown surface `ask` cannot share the screen with, and why it closes.
fn excluded(ask: &OpenAsk, facts: &Facts) -> Option<(Shown, Why)> {
    match ask {
        // A grabbing popup closes the overlays (the launcher and the notepad save), then the popup
        // it replaces; a tooltip only replaces a popup.
        OpenAsk::Popup(p) => {
            let grabs = p.kind().grabs();
            let overlay = facts.overlays().next().filter(|_| grabs).map(|o| (Shown::Overlay(o), Why::Overlay(overlay_close(o))));
            overlay.or_else(|| facts.popup().map(|_| (Shown::Popup, Why::Popup(PopupClose::Replaced))))
        }
        // An overlay closes a popup and every overlay shown, itself included.
        OpenAsk::Overlay(_) => facts
            .popup()
            .map(|_| (Shown::Popup, Why::Popup(PopupClose::Launcher)))
            .or_else(|| facts.overlays().next().map(|o| (Shown::Overlay(o), Why::Overlay(CloseReason::Replaced)))),
    }
}

/// How a popup's open closes an overlay: the launcher and the notepad see a click outside, the
/// capture overlays a replacement.
fn overlay_close(o: OverlayKind) -> CloseReason {
    match o {
        OverlayKind::Launcher | OverlayKind::Notes => CloseReason::ClickOutside,
        OverlayKind::Select | OverlayKind::Pick => CloseReason::Replaced,
    }
}
