//! The compositor and layer-shell callbacks of the bar's surfaces.
//!
//! They are scale changes, frames, closes (an output that went away) and configures.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use crate::shell::overlay::CloseReason;
use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure};

use crate::features::captures::{Lost, SelectOut};
use crate::features::launcher::launcher_configured;
use crate::shell::guard::guarded;
use crate::wayland::app::App;
use crate::wayland::app::surface::restore::should_restore_once;
use crate::wayland::surface_id::SurfaceId;

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, f: i32) {
        // Ownership decided first, outside any guard (`surface_id`): a panic inside `OpenLauncher::rescale` must never
        // make a BAR surface's own scale change look handled. A scrim's change reaches `rescale`, which ignores it.
        let Some(id) = self.surface_id(surface) else { return };
        match id {
            SurfaceId::Launcher => {
                self.launcher_guarded("scale", |app| {
                    if app.launcher.as_mut().is_some_and(|o| o.rescale(surface, f, &mut app.fonts, app.bar.config.height)) {
                        app.launcher_redraw();
                    }
                });
            }
            SurfaceId::Notes => {
                self.notes_guarded("scale", |app| app.notes.rescale(surface, f, &mut app.fonts, &app.roles, app.bar.config.height));
            }
            SurfaceId::Select => {
                self.select_guarded("scale", |app| {
                    app.select.scale(f, &mut app.fonts, &app.roles, app.bar.config.height);
                    SelectOut::Nothing
                });
            }
            SurfaceId::Pick => {
                self.pick_guarded("scale", |app| app.pick.scale(f, &mut app.fonts, &app.roles, app.bar.config.height));
            }
            SurfaceId::Wallpaper => {
                let out = guarded("scale", || self.wallpaper.scale_changed(surface, f, &self.shm));
                if let Some(out) = out {
                    self.map_wallpaper(out);
                }
            }
            SurfaceId::Bubbles => {
                let (bubbles, mut ctx) = crate::features::notify::BubbleCtx::split(self);
                bubbles.scale_changed(surface, f, &mut ctx);
            }
            SurfaceId::Osd => {
                self.osd.rescale(surface, f, &mut self.fonts, self.bar.config.height);
            }
            SurfaceId::Popup => {
                let (popups, mut ctx) = crate::shell::popup::popups::Popups::split(self);
                popups.rescale(surface, f, &mut ctx);
            }
            SurfaceId::Bar(i) => {
                if self.surfaces[i].scale != f {
                    self.surfaces[i].scale = f;
                    self.surfaces[i].last = None;
                    self.draw(i);
                    self.hover_module_moved();
                }
            }
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        // The tray asks for frames (its dirty properties, re-read once), and the open launcher's box
        // (the switches' states, drawn once).
        if !self.tray.clear_frame_of(surface) {
            self.launcher_guarded("tools state", |app| {
                if app.launcher.as_mut().is_some_and(|o| o.frame_due(surface)) {
                    app.launcher_redraw();
                }
            });
            return;
        }
        let Some(conn) = self.bus.conn_mut() else { return };
        let out = conn.on_frame();
        self.bus_output(out);
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        // Ownership decided first, outside any guard: same reasoning as `scale_factor_changed`. Only a
        // bar surface reaches the restore logic below; every other kind is handled in its own arm.
        let surface = layer.wl_surface();
        let Some(id) = self.surface_id(surface) else { return };
        let i = match id {
            SurfaceId::Launcher => {
                self.launcher_guarded("closed", |app| {
                    if app.launcher.as_mut().is_some_and(|o| o.layer_closed(surface)) {
                        app.launcher_close(CloseReason::OutputGone);
                    }
                });
                return;
            }
            SurfaceId::Notes => {
                self.notes_guarded("closed", |app| app.notes_layer_closed(surface));
                return;
            }
            SurfaceId::Select => {
                self.select_guarded("closed", |app| app.select.close(Lost::LayerClosed.select()));
                return;
            }
            SurfaceId::Pick => {
                self.pick_guarded("closed", |app| app.pick.close(Lost::LayerClosed.pick()));
                return;
            }
            SurfaceId::Wallpaper => return guarded("closed", || self.wallpaper.closed(surface)).unwrap_or_default(),
            SurfaceId::Bubbles => return self.bubbles.layer_closed(self.loop_handle.as_ref()),
            SurfaceId::Osd => return self.osd.layer_closed(self.loop_handle.as_ref()),
            SurfaceId::Popup => return, // a popup is never a layer surface
            SurfaceId::Bar(i) => i,
        };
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
        let output = self.remove(i);
        if !self.bar_hidden {
            let already_pending = self.pending_restore.contains(&output);
            if !already_pending && should_restore_once(&output, &self.awaiting_configure, self.outputs.outputs()) {
                self.pending_restore.push(output);
            }
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        // Ownership decided first, outside any guard: same reasoning as `scale_factor_changed`.
        let surface = layer.wl_surface();
        let Some(id) = self.surface_id(surface) else { return };
        let i = match id {
            SurfaceId::Launcher => {
                self.launcher_guarded("configure", |app| launcher_configured(app, surface, c.new_size));
                return;
            }
            SurfaceId::Notes => {
                self.notes_guarded("configure", |app| {
                    app.notes.configured(surface, c.new_size, &mut app.fonts, &app.roles, app.bar.config.height)
                });
                return;
            }
            SurfaceId::Select => {
                self.select_guarded("configure", |app| {
                    app.select.configured(c.new_size, &mut app.fonts, &app.roles, app.bar.config.height);
                    SelectOut::Nothing
                });
                return;
            }
            SurfaceId::Pick => {
                self.pick_guarded("configure", |app| app.pick.configured(c.new_size, &mut app.fonts, &app.roles, app.bar.config.height));
                return;
            }
            SurfaceId::Wallpaper => {
                let out = guarded("configure", || self.wallpaper.configured(surface, c.new_size, &self.shm));
                return out.into_iter().for_each(|out| self.map_wallpaper(out));
            }
            SurfaceId::Bubbles => {
                let (bubbles, mut ctx) = crate::features::notify::BubbleCtx::split(self);
                return bubbles.configured(c.new_size, &mut ctx);
            }
            SurfaceId::Osd => return self.osd.configured(c.new_size, &mut self.fonts, &self.roles, self.bar.config.height),
            SurfaceId::Popup => return, // a popup is never a layer surface
            SurfaceId::Bar(i) => i,
        };
        if self.surfaces[i].apply_configure(c.new_size) {
            // First configure of THIS surface: the restore (if there was one pending) succeeded, the
            // output can again be restored in the future if the compositor closes its surface again.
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
