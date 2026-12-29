//! The box's draw: the frame the model renders, painted into the box's buffer and committed.

use super::*;
use alpheus_common::theme::roles::Roles;
use alpheus_launcher::files::preview::preview_content::PreviewContent;
use alpheus_paint::pixels;
use smithay_client_toolkit::compositor::FrameCallbackData;
use smithay_client_toolkit::reexports::client::Dispatch;
use smithay_client_toolkit::reexports::client::protocol::wl_callback::WlCallback;

impl OpenLauncher {
    /// A switch's state changed: drawn at the next frame callback, not now (the states are read one
    /// by one, sixteen of them at each Tools open).
    pub(crate) fn switch_changed<D>(&mut self, qh: &QueueHandle<D>)
    where
        D: Dispatch<WlCallback, FrameCallbackData> + 'static,
    {
        // Before the first configure there is no frame to wait for: the configure draws the box.
        if !self.configured || !self.switches.changed() {
            return;
        }
        let surface = self.box_layer.wl_surface();
        surface.frame(qh, FrameCallbackData(surface.clone()));
        // One pixel of damage: a commit with none may get no frame callback (docs/decisions.md,
        // "A burst of tray changes is redrawn once per frame callback").
        surface.damage_buffer(0, 0, 1, 1);
        surface.commit();
    }

    /// A frame callback on `surface`. True: it is the box's, and a change waits to be drawn.
    pub(crate) fn frame_due(&mut self, surface: &wl_surface::WlSurface) -> bool {
        self.box_layer.wl_surface() == surface && self.switches.frame()
    }

    /// Whether `rows` and `thumbnail` are what the last commit drew.
    fn is_on_screen(&self, rows: &Boxed, thumbnail: Option<(&str, u64)>) -> bool {
        self.last.as_ref().is_some_and(|(r, t)| r == rows && t.as_ref().map(|(p, g)| (p.as_str(), *g)) == thumbnail)
    }

    /// Draws the frame the model renders into a free buffer and commits it; nothing when the box is not
    /// configured yet, when the frame on screen is the same, or when both buffers are held (`waiting`).
    pub(super) fn draw(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if !self.configured {
            return;
        }
        self.switches.drawn();
        let e = self.scale.max(1);
        let row_height = height * e as u32;
        let rows = view::render::render_with(&self.model, &self.layout, fonts);
        // The rows do not carry a thumbnail's pixels: a frame is skipped only if its thumbnail is on screen too.
        let thumbnail = self.model.thumbnail_id();
        if self.is_on_screen(&rows, thumbnail) {
            // Back to the frame on screen while a draw waited: nothing left to draw.
            self.waiting = false;
            return;
        }
        let (w, h) = (self.size.0 * e as u32, self.size.1 * e as u32);
        let OpenLauncher { buffers, pool, box_layer, waiting, .. } = self;
        let used = match pick_buffer_or_wait(buffers, pool, w, h) {
            Pick::Buffer(i) => i,
            Pick::Wait => {
                *waiting = true;
                return;
            }
            Pick::Failed => return,
        };
        *waiting = false;
        let Some(px) = buffers[used].0.canvas(pool) else {
            log(&format!("launcher buffer {w}×{h}: unexpectedly busy"));
            return;
        };
        // A Tools question waiting for its second Enter turns the frame urgent; its row changes
        // with it, so the `last` check above never skips that frame.
        fonts.paint_boxed(&rows, roles, px, w, h, row_height, e, view::render::frame_ink(&self.model));
        // Quick Look's thumbnail goes over the blank pane the card left under its title, inside the
        // frame the rows were laid in; the frame's rounded edge is drawn before, so it is never covered.
        if let Some(PreviewContent::Thumb(t)) = self.model.preview() {
            let frame = fonts.boxed_frame(e, rows.edge).fitted(rows.cells(), fonts.advance(e), row_height, (w, h));
            let area = view::panel::files::preview_area(&self.model, &self.layout, (frame.side, frame.top), row_height, |c| fonts.edge(c));
            if let Some(area) = area {
                pixels::blit_scaled(px, w, h, area, (t.width, t.height, &t.rgba));
            }
        }
        let surface = box_layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        box_layer.commit();
        self.last = Some((rows, thumbnail.map(|(p, g)| (p.to_owned(), g))));
        if !self.shown_logged {
            self.shown_logged = true;
            let place = self.output_name.as_deref().unwrap_or("the compositor's choice of output");
            log(&format!("launcher shown on {place} ({w}×{h} px) in {} µs", self.requested_at.elapsed().as_micros()));
        }
    }
}

/// A configure of a launcher surface: the box is drawn once it took its size.
pub(crate) fn launcher_configured(app: &mut App, surface: &wl_surface::WlSurface, size: (u32, u32)) {
    if app.launcher.as_mut().is_some_and(|o| o.configured(surface, size, &mut app.fonts, app.bar.config.height)) {
        app.launcher_redraw();
    }
}

impl App {
    /// Re-renders after a model change (key, click, catalog, windows). Never resizes: the box's size
    /// is decided at open (2026-10-05, the preview never makes it jump); only a scale change and an
    /// imposed configure size change it.
    pub(crate) fn launcher_redraw(&mut self) {
        // Every redraw (a key, a click, any mail) first loads the file the selection names (Quick Look).
        outcome::preview_sync(self);
        let height = self.bar.config.height;
        let App { launcher, fonts, roles, .. } = self;
        if let Some(open) = launcher.as_mut() {
            open.draw(fonts, roles, height);
        }
    }
}
