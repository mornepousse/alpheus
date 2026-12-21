//! The routing of the small layer surfaces (the bubbles, then the OSD pill) out of the bar's
//! handlers: one call each, true when one of them took the event.
//!
//! A move out of `wayland/mod.rs`, the order of the ownership checks kept exactly: the ceiling of
//! that file only goes down.
//!
//! See: docs/decisions.md.

use super::*;

fn surface_owned(app: &App, surface: &wl_surface::WlSurface) -> bool {
    crate::features::voice::surface::owns(app, surface)
}

/// A scale change of a small surface's own.
pub(super) fn scale(app: &mut App, surface: &wl_surface::WlSurface, f: i32) -> bool {
    if surface_owned(app, surface) {
        crate::features::voice::surface::scale(app, f);
        return true;
    }
    let (bubbles, mut ctx) = crate::features::notify::BubbleCtx::split(app);
    if bubbles.scale_changed(surface, f, &mut ctx) {
        return true;
    }
    app.osd.rescale(surface, f, &mut app.fonts, app.bar.config.height)
}

/// The compositor closed a small surface.
pub(super) fn closed(app: &mut App, layer: &LayerSurface) -> bool {
    if app.bubbles.owns(layer.wl_surface()) {
        app.bubbles.layer_closed(app.loop_handle.as_ref());
        return true;
    }
    if app.osd.owns(layer.wl_surface()) {
        app.osd.layer_closed(app.loop_handle.as_ref());
        return true;
    }
    if surface_owned(app, layer.wl_surface()) {
        crate::features::voice::surface::closed(app);
        return true;
    }
    false
}

/// A configure of a small surface.
pub(super) fn configured(app: &mut App, layer: &LayerSurface, size: (u32, u32)) -> bool {
    if app.bubbles.owns(layer.wl_surface()) {
        let (bubbles, mut ctx) = crate::features::notify::BubbleCtx::split(app);
        bubbles.configured(size, &mut ctx);
        return true;
    }
    if app.osd.owns(layer.wl_surface()) {
        app.osd.configured(size, &mut app.fonts, &app.roles, app.bar.config.height);
        return true;
    }
    if surface_owned(app, layer.wl_surface()) {
        crate::features::voice::surface::configured(app, size);
        return true;
    }
    false
}

/// A pointer event on a small surface.
pub(super) fn pointer(app: &mut App, conn: &Connection, ev: &PointerEvent) -> bool {
    if app.bubbles_pointer(conn, ev) {
        return true;
    }
    if app.osd.owns(&ev.surface) {
        // Its input region is empty: an event here is a bug, never the bar's.
        log("osd: a pointer event reached the pill");
        return true;
    }
    crate::features::voice::surface::pointer(app, conn, ev)
}
