//! The compositor and layer-shell callbacks of the bar's surfaces: scale changes, frames, closes
//! (an output that went away) and configures.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use super::*;
use crate::features::captures::{At, Lost};

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, f: i32) {
        // Ownership decided first, outside any guard: a panic inside `OpenLauncher::rescale` must never make a
        // BAR surface's own scale change look handled.
        if self.launcher.as_ref().is_some_and(|o| o.owns_box(surface)) {
            self.launcher_guarded("scale", |app| {
                if app.launcher.as_mut().is_some_and(|o| o.rescale(surface, f, &mut app.fonts, app.bar.config.height)) {
                    app.launcher_redraw();
                }
            });
            return;
        }
        if self.notes.owns_box(surface) {
            self.notes_guarded("scale", |app| app.notes.rescale(surface, f, &mut app.fonts, &app.roles, app.bar.config.height));
            return;
        }
        if self.select.owns(surface) {
            self.select_guarded("scale", |app| app.select.scale(f, &mut app.fonts, &app.roles, app.bar.config.height));
            return;
        }
        if self.pick.owns(surface) {
            self.pick_guarded("scale", |app| app.pick_scale(f));
            return;
        }
        if self.wallpaper.owns(surface) {
            self.wallpaper_scale(surface, f);
            return;
        }
        if small::scale(self, surface, f) {
            return;
        }
        let (popups, mut ctx) = PaintCtx::split(self);
        if popups.rescale(surface, f, &mut ctx) {
            return;
        }
        if let Some(i) = self.index(surface)
            && self.surfaces[i].scale != f
        {
            self.surfaces[i].scale = f;
            self.surfaces[i].last = None;
            self.draw(i);
            self.hover_module_moved();
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        // Only the tray asks for frames: its dirty properties, re-read once.
        if !self.tray.clear_frame_of(surface) {
            return;
        }
        let Some(tray) = self.tray.conn_mut() else { return };
        let out = tray.on_frame();
        self.tray_output(out);
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

/// A configure of a launcher surface: the box is drawn once it took its size.
fn launcher_configured(app: &mut App, surface: &wl_surface::WlSurface, size: (u32, u32)) {
    if app.launcher.as_mut().is_some_and(|o| o.configured(surface, size, &mut app.fonts, app.bar.config.height)) {
        app.launcher_redraw();
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        // Ownership decided first, outside any guard: same reasoning as `scale_factor_changed`. Checked
        // before the bar's own restore logic below even gets a chance to
        // read: a launcher surface never goes through it.
        if self.launcher.as_ref().is_some_and(|o| o.owns_surface(layer.wl_surface())) {
            self.launcher_guarded("closed", |app| {
                if app.launcher.as_mut().is_some_and(|o| o.layer_closed(layer.wl_surface())) {
                    app.launcher_close(CloseReason::OutputGone);
                }
            });
            return; // a launcher surface: the bar's restore logic is not involved
        }
        if self.notes.owns_surface(layer.wl_surface()) {
            self.notes_guarded("closed", |app| app.notes_layer_closed(layer.wl_surface()));
            return; // the pad's surface: the bar's restore logic is not involved
        }
        let at = At::Surface(layer.wl_surface());
        if let Some(why) = self.select.closes_on(Lost::LayerClosed, at) {
            self.select_guarded("closed", |app| app.select_close(why));
            return; // the selector's surface: the bar's restore logic is not involved
        }
        if let Some(why) = self.pick.closes_on(Lost::LayerClosed, at) {
            self.pick_guarded("closed", |app| app.pick_close(why));
            return; // the picker's surface: the bar's restore logic is not involved
        }
        if self.wallpaper.owns(layer.wl_surface()) {
            self.wallpaper_closed(layer.wl_surface());
            return; // a backdrop: the bar's restore logic is not involved
        }
        if small::closed(self, layer) {
            return; // the bubbles' or the pill's surface: the bar's restore logic is not involved
        }
        // The compositor closed the surface. Usually (screen unplugged),
        // `output_destroyed` follows: we forget this bar, the others carry
        // on, never a stop here. But if the output still exists (see
        // `should_restore`), the compositor expects it to be restored —
        // otherwise this screen would stay without a bar until the next
        // output change.
        //
        // This only MARKS the output (`pending_restore`); it does not place
        // it back right away. Some compositors send `closed` and the
        // matching `output_destroyed` as two events of the very same
        // dispatch batch, `closed` first: deciding here, synchronously,
        // would see the output as still known (its `output_destroyed`
        // hasn't run yet) and restore it, only for `output_destroyed` a
        // moment later to tear it right back down — an extra remove+place
        // pair with no purpose. `restore_pending`, called once the whole
        // batch has been dispatched (`startup::run`), sees the true end
        // state instead.
        //
        // `should_restore_once` (bounding restores to one per output as
        // long as a `configure` hasn't succeeded — see `configure`, further
        // below) is checked against BOTH `awaiting_configure` (already
        // placed, awaiting its first `configure`) and `pending_restore`
        // (already marked this batch, not yet placed): without the second
        // check, a compositor that closed the surface in a loop within one
        // batch (a bug, a protocol violation) could mark the same output
        // more than once before `restore_pending` ever runs.
        if let Some(i) = self.index(layer.wl_surface()) {
            let output = self.remove(i);
            let already_pending = self.pending_restore.contains(&output);
            if !already_pending && should_restore_once(&output, &self.awaiting_configure, self.outputs.outputs()) {
                self.pending_restore.push(output);
            }
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        // Ownership decided first, outside any guard: same reasoning as `scale_factor_changed`.
        if self.launcher.as_ref().is_some_and(|o| o.owns_surface(layer.wl_surface())) {
            self.launcher_guarded("configure", |app| launcher_configured(app, layer.wl_surface(), c.new_size));
            return;
        }
        if self.notes.owns_surface(layer.wl_surface()) {
            self.notes_guarded("configure", |app| {
                app.notes.configured(layer.wl_surface(), c.new_size, &mut app.fonts, &app.roles, app.bar.config.height)
            });
            return;
        }
        if self.select.owns(layer.wl_surface()) {
            self.select_guarded("configure", |app| app.select.configured(c.new_size, &mut app.fonts, &app.roles, app.bar.config.height));
            return;
        }
        if self.pick.owns(layer.wl_surface()) {
            self.pick_guarded("configure", |app| app.pick_configured(c.new_size));
            return;
        }
        if self.wallpaper.owns(layer.wl_surface()) {
            self.wallpaper_configured(layer.wl_surface(), c.new_size);
            return;
        }
        if small::configured(self, layer, c.new_size) {
            return;
        }
        let Some(i) = self.index(layer.wl_surface()) else { return };
        // First configure of THIS surface: the restore (if there was one
        // pending) succeeded, the output can again be restored in the
        // future if the compositor closes its surface again.
        let first_configure = !self.surfaces[i].configured;
        // Any configure but the answer to an earlier placement ends a style switch's hold: paint
        // again, at the new size.
        let s = &mut self.surfaces[i];
        let held = s.placing;
        s.placing = still_placing(s.placing, c.new_size.1, s.placed_from, s.answered);
        s.answered = s.answered.saturating_add(1);
        if held && !s.placing {
            s.last = None;
        }
        if self.surfaces[i].width != c.new_size.0 {
            self.surfaces[i].last = None;
        }
        self.surfaces[i].width = c.new_size.0;
        self.surfaces[i].configured = true;
        if first_configure {
            let output = self.surfaces[i].output.clone();
            self.awaiting_configure.retain(|s| *s != output);
        }
        self.draw(i);
        // A resize may move the hovered module from under a pending tooltip.
        self.hover_module_moved();
        // Signals that came before any bar was configured asked no frame yet:
        // ask it now, on a surface that has a buffer (drawn just above).
        self.tray_sync();
    }
}
