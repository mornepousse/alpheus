//! Whose surface is this? One lookup over each owner's own `owns*`, and the handlers of
//! `layer.rs`, `pointer.rs` and the keyboard's `leave` route by one exhaustive `match` on its
//! answer: a new kind of surface that forgets a handler fails to compile. Nothing is stored: a
//! registry would be a second copy of what each owner knows.
//!
//! The lookup runs before any guard: a panic inside an owner's code never decides whose a surface
//! is (a bar surface's own event must not look handled because an overlay panicked).
//!
//! See: docs/ARCHITECTURE.md ("The surface lookup").

use super::*;

/// The owner of a surface: the open overlays and small surfaces, the popup, or bar `i`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceId {
    Launcher,
    Notes,
    Select,
    Pick,
    Wallpaper,
    Voice,
    Bubbles,
    Osd,
    Popup,
    Bar(usize),
}

/// Every kind but the bars, in the order the lookup asks them. The surfaces are disjoint, so the
/// order only decides which owner answers first, and an owner asked late costs nothing.
const ASKED: [SurfaceId; 9] = [
    SurfaceId::Launcher,
    SurfaceId::Notes,
    SurfaceId::Select,
    SurfaceId::Pick,
    SurfaceId::Wallpaper,
    SurfaceId::Voice,
    SurfaceId::Bubbles,
    SurfaceId::Osd,
    SurfaceId::Popup,
];

/// The first kind whose `owns` says yes, else the bar `bar` finds (asked last: the only scan).
fn identify(owns: impl Fn(SurfaceId) -> bool, bar: impl FnOnce() -> Option<usize>) -> Option<SurfaceId> {
    ASKED.into_iter().find(|id| owns(*id)).or_else(|| bar().map(SurfaceId::Bar))
}

impl App {
    /// The owner of `surface`, by identity; None when no one is (a surface already gone).
    pub(crate) fn surface_id(&self, surface: &wl_surface::WlSurface) -> Option<SurfaceId> {
        let owns = |id| match id {
            SurfaceId::Launcher => self.launcher.as_ref().is_some_and(|o| o.owns_surface(surface)),
            SurfaceId::Notes => self.notes.owns_surface(surface),
            SurfaceId::Select => self.select.owns(surface),
            SurfaceId::Pick => self.pick.owns(surface),
            SurfaceId::Wallpaper => self.wallpaper.owns(surface),
            SurfaceId::Voice => crate::features::voice::surface::owns(self, surface),
            SurfaceId::Bubbles => self.bubbles.owns(surface),
            SurfaceId::Osd => self.osd.owns(surface),
            SurfaceId::Popup => self.popup.owns(surface),
            SurfaceId::Bar(_) => false, // found by `bar_index`, below
        };
        identify(owns, || bar_index(&self.surfaces, surface))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_id_agrees_with_owns() {
        for id in ASKED {
            assert_eq!(identify(|asked| asked == id, || Some(7)), Some(id), "{id:?} owns it: it answers, not the bar");
        }
        assert_eq!(identify(|_| false, || Some(7)), Some(SurfaceId::Bar(7)), "no overlay owns it: the bar that holds it");
        assert_eq!(identify(|_| false, || None), None, "no one owns it: no one answers");
    }

    #[test]
    fn a_bar_is_looked_up_only_when_no_overlay_owns_the_surface() {
        let asked = std::cell::Cell::new(false);
        identify(
            |id| id == SurfaceId::Osd,
            || {
                asked.set(true);
                None
            },
        );
        assert!(!asked.get(), "an owned surface never scans the bars");
    }

    #[test]
    fn every_surface_id_has_an_arm() {
        // Exhaustive without a wildcard: a new kind fails to compile here, then in each handler's
        // `match`. `every` lists the kinds this match names; the lookup must ask each, once.
        let every = [
            SurfaceId::Launcher,
            SurfaceId::Notes,
            SurfaceId::Select,
            SurfaceId::Pick,
            SurfaceId::Wallpaper,
            SurfaceId::Voice,
            SurfaceId::Bubbles,
            SurfaceId::Osd,
            SurfaceId::Popup,
        ];
        for id in every {
            match id {
                SurfaceId::Launcher
                | SurfaceId::Notes
                | SurfaceId::Select
                | SurfaceId::Pick
                | SurfaceId::Wallpaper
                | SurfaceId::Voice
                | SurfaceId::Bubbles
                | SurfaceId::Osd
                | SurfaceId::Popup
                | SurfaceId::Bar(_) => {}
            }
            assert_eq!(ASKED.iter().filter(|asked| **asked == id).count(), 1, "{id:?} is asked exactly once");
        }
        assert_eq!(ASKED.len(), every.len(), "the lookup asks no kind this list lacks");
    }
}
