//! The pointer's resting place on the bar, on the daemon: what `Hover` tracks, its tooltip timer and
//! the bar surface the tracked zone was seen on.
//!
//! Never:
//! - arm the timer except on an `Arm` (`follow`): with the pointer anywhere else nothing is armed;
//! - find the tracked bar by an output's name: `surface` is its identity, set where the surface is
//!   known and cleared whenever the model cancels
//!   (`hover_fire_finds_its_bar_by_surface_identity_never_by_name`).
//!
//! See: docs/features/tray.md ("Tooltips"), docs/features/bar.md.

use crate::deadline::DeadlineTimer;
use crate::popup::Anchor;
use crate::session_bus::hover::{Hover, HoverChange, HoverKey, HoverRef};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use std::time::Instant;

/// The hover model, the timer of its tooltip and the bar surface the tracked icon or module was
/// last seen on.
pub(crate) struct HoverApp {
    model: Hover,
    /// Armed only while the pointer rests on an icon or a module with a tooltip.
    timer: DeadlineTimer,
    /// The bar surface the tracked zone was last seen on, set by `hover_moved` (which knows the
    /// exact surface); `hover_fire` locates the bar by this IDENTITY, never by re-deriving it from
    /// `Anchor::output` — a name that `update_output` can change, or that two bars could briefly
    /// share, in the ≤ ½ s between arming and firing.
    surface: Option<WlSurface>,
}

impl HoverApp {
    pub(crate) fn new() -> HoverApp {
        HoverApp { model: Hover::new(), timer: DeadlineTimer::new(), surface: None }
    }

    pub(crate) fn moved(&mut self, found: Option<(HoverRef<'_>, u16, u16)>, output: &str, now: Instant) -> HoverChange {
        self.model.moved(found, output, now)
    }

    pub(crate) fn cancel(&mut self) -> HoverChange {
        self.model.cancel()
    }

    pub(crate) fn fire(&mut self, now: Instant) -> Option<(HoverKey, Anchor)> {
        self.model.fire(now)
    }

    pub(crate) fn target(&self) -> Option<(HoverRef<'_>, &Anchor)> {
        self.model.target()
    }

    /// The bar surface the tracked zone was seen on.
    pub(crate) fn surface(&self) -> Option<&WlSurface> {
        self.surface.as_ref()
    }

    pub(crate) fn set_surface(&mut self, surface: WlSurface) {
        self.surface = Some(surface);
    }

    /// What `change` asks of the timer: None for nothing; else the deadline to arm (`Some`) or None
    /// to remove it. A cancel forgets the surface with it.
    pub(crate) fn follow(&mut self, change: HoverChange) -> Option<Option<Instant>> {
        match change {
            HoverChange::Nothing => None,
            HoverChange::Arm(at) => Some(Some(at)),
            HoverChange::Cancel => {
                self.surface = None;
                Some(None)
            }
        }
    }

    /// Arms the timer at `deadline`, removes it when None.
    pub(crate) fn sync<D: 'static>(
        &mut self,
        handle: Option<&LoopHandle<'static, D>>,
        deadline: Option<Instant>,
        fire: fn(&mut D, Instant),
    ) {
        self.timer.sync_opt(handle, deadline, fire);
    }

    /// Called first by the timer's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.timer.fired();
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the hover object: what a change asks of the timer, and that the timer exists only
    //! while a tooltip is pending.
    use super::*;
    use smithay_client_toolkit::reexports::calloop::EventLoop;
    use std::time::Duration;

    fn noop(_: &mut (), _: Instant) {}

    #[test]
    fn a_change_asks_the_timer_only_to_arm_or_remove() {
        let (mut h, at) = (HoverApp::new(), Instant::now() + Duration::from_millis(500));
        assert_eq!(h.follow(HoverChange::Nothing), None, "nothing changed: the timer is left alone");
        assert_eq!(h.follow(HoverChange::Arm(at)), Some(Some(at)));
        assert_eq!(h.follow(HoverChange::Cancel), Some(None), "a cancel removes it");
    }

    #[test]
    fn the_timer_is_armed_only_while_a_tooltip_is_pending() {
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        let mut h = HoverApp::new();
        assert!(!h.timer.is_armed(), "nothing armed at rest");
        assert!(h.surface().is_none() && h.target().is_none());
        h.sync(Some(&l.handle()), Some(Instant::now() + Duration::from_millis(500)), noop);
        assert!(h.timer.is_armed());
        h.fired();
        assert!(!h.timer.is_armed(), "fired: gone until the next arm");
        h.sync(Some(&l.handle()), Some(Instant::now() + Duration::from_millis(500)), noop);
        let removal = h.follow(HoverChange::Cancel).unwrap();
        h.sync(Some(&l.handle()), removal, noop);
        assert!(!h.timer.is_armed(), "the pointer left: removed");
    }
}
