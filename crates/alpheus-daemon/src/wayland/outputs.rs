//! The output handler: an output added, updated or gone, and what each surface kind does about it.
//!
//! A move out of `wayland/mod.rs`, kept verbatim: the ceiling of that file only goes down.
//!
//! See: docs/ARCHITECTURE.md.

use super::*;
use crate::features::captures::Lost;
use crate::shell::guard::guarded;

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.auto.output_added(&output, qh);
        // Hot-plugged while the launcher is open: it gets a scrim too, so a
        // click on it closes the launcher like any output already shown had.
        self.launcher_guarded("output added", |app| app.launcher_output_added(qh, output.clone()));
        self.notes_guarded("output added", |app| app.notes_output_added(qh, output.clone()));
        self.wallpaper_output_added(qh, &output);
        self.place(qh, output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        // The size may have arrived or changed: `tab`'s inset depends on it. First, so the draw
        // below never paints at the old placement's size.
        if self.surfaces.iter().any(|s| s.output == output && s.placement != self.bar_placement(&output)) {
            self.apply_bar_placement();
        }
        // Name announced or changed afterwards: the shown workspaces depend on it.
        let name = self.outputs.info(&output).and_then(|i| i.name);
        if let Some(i) = self.surfaces.iter().position(|s| s.output == output)
            && let Some(n) = name.filter(|n| *n != self.surfaces[i].name)
        {
            self.surfaces[i].name = n;
            self.surfaces[i].last = None;
            self.draw(i);
            self.hover_module_moved();
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.auto.output_removed(&output);
        self.launcher_guarded("output", |app| {
            if app.launcher.as_mut().is_some_and(|o| o.output_gone(&output)) {
                app.launcher_close(CloseReason::OutputGone);
            }
        });
        self.notes_guarded("output", |app| app.notes_output_gone(&output));
        self.select_guarded("output", |app| {
            if let Some(why) = app.select.closes_on(Lost::OutputGone, &output) {
                app.select_close(why);
            }
        });
        self.pick_guarded("output", |app| {
            if let Some(why) = app.pick.closes_on(Lost::OutputGone, &output) {
                app.pick_close(why);
            }
        });
        let _ = guarded("output gone", || self.wallpaper.output_gone(&output));
        self.bubbles.output_gone(&output, self.loop_handle.as_ref());
        self.osd.output_gone(&output, self.loop_handle.as_ref());
        crate::features::voice::surface::output_gone(self, &output);
        if let Some(i) = self.surfaces.iter().position(|s| s.output == output) {
            self.remove(i);
        }
        // A truly destroyed output will never be restored again: any
        // pending restore for it (if `closed` had just restored it with no
        // configure yet succeeding, or marked it for restoration this same
        // batch) would serve no more purpose — bounded memory, not an
        // output forgotten per session that piles up. `restore_pending`
        // would filter it out anyway (`pending_restores`), but dropping it
        // here too keeps both lists free of outputs already known gone,
        // rather than relying on that one later check alone.
        self.awaiting_configure.retain(|s| *s != output);
        self.pending_restore.retain(|s| *s != output);
    }
}
