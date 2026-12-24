//! Which lock surface is which, which one has the field, and repainting them.

use super::*;

impl App {
    pub(super) fn surface_of(&self, wl: &wl_surface::WlSurface) -> Option<usize> {
        self.surfaces.iter().position(|s| s.lock_surface.wl_surface() == wl)
    }

    /// The output the field is on: the one whose lock surface has the keyboard, else the first.
    pub(super) fn active(&self) -> Option<usize> {
        let focused = layout::focused(
            self.focus.as_ref(),
            self.surfaces.iter().map(|s| (s.lock_surface.wl_surface(), s.content.as_ref().map(|c| &c.surface))),
        );
        layout::active(focused, self.surfaces.len())
    }

    /// Everything again on surface `i`.
    pub(super) fn refresh(&mut self, i: usize) {
        // Every full paint shows the time as it is now (a configure racing the minute, a resume).
        self.clock_now();
        self.paint_content(i);
        self.paint(i);
    }

    /// The active output's content (the whole box: one small buffer, no partial paint to track).
    pub(super) fn repaint_field(&mut self) {
        if let Some(i) = self.active() {
            self.paint_content(i);
        }
    }
}
