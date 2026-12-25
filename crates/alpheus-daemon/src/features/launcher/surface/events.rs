//! What the open launcher does when its surfaces change.
//!
//! The changes: ownership, scale, configure, close, a released buffer, a click.
//!
//! See: docs/features/launcher.md

use super::*;

impl OpenLauncher {
    /// A dmenu client that hung up has nobody left to answer: its reply is forgotten and the
    /// launcher should close. True: it did.
    pub(crate) fn client_hung_up(&mut self) -> bool {
        if !self.reply.as_ref().is_some_and(|p| p.hung_up()) {
            return false;
        }
        log("launcher: the dmenu client hung up");
        self.reply = None;
        true
    }

    /// Whether `surface` is the box OR one of its scrims (both receive `configure` and `closed`):
    /// checked outside any guard (`App::surface_id`, wayland/surface_id.rs, decides which side
    /// handles the event before any launcher code, panicking or not, ever runs).
    pub(crate) fn owns_surface(&self, surface: &wl_surface::WlSurface) -> bool {
        let is_scrim = self.scrims.iter().any(|s| s.layer.wl_surface() == surface);
        self.box_layer.wl_surface() == surface || is_scrim
    }

    /// After a scale change: the open layout recomputed at the new scale (same rule,
    /// `open_layout`), the box resized if its logical size moved (set_size + commit, redraw on
    /// configure). True: the size did not move, the frame is drawn again now.
    fn resize(&mut self, fonts: &mut Fonts, height: u32) -> bool {
        let e = self.scale.max(1);
        let advance = fonts.advance(e);
        let row_height = height * e as u32;
        let frame = box_frame(fonts, e, &self.model);
        let (layout, wanted) = resized_layout(self.imposed_size, self.output_size, &self.model, advance, row_height, e, &frame);
        view::panel::fit(&mut self.model, &layout);
        self.layout = layout;
        match plan_redraw(self.size, wanted, self.configured) {
            Redraw::Wait => false,
            Redraw::Resize(w, h) => {
                self.size = (w, h);
                self.box_layer.set_size(w, h);
                self.box_layer.commit();
                self.last = None;
                false
            }
            Redraw::Draw => true,
        }
    }

    /// Scale change of the box: the new scale kept and the layout refitted (`resize`). True: a frame
    /// is due. The caller (`scale_factor_changed`, wayland/app/surface/layer.rs) looks the surface up first.
    pub(crate) fn rescale(&mut self, surface: &wl_surface::WlSurface, factor: i32, fonts: &mut Fonts, height: u32) -> bool {
        if self.box_layer.wl_surface() != surface {
            return false;
        }
        if self.scale == factor {
            return false;
        }
        self.scale = factor;
        self.last = None;
        self.resize(fonts, height)
    }

    /// A configure for a launcher surface; the caller (`configure`, wayland/app/surface/layer.rs) checks
    /// `owns_surface` first. A scrim gets its buffer; the box takes the size the compositor imposes
    /// (if it differs), and true says it is configured and a frame is due.
    pub(crate) fn configured(&mut self, surface: &wl_surface::WlSurface, size: (u32, u32), fonts: &mut Fonts, height: u32) -> bool {
        if self.box_layer.wl_surface() == surface {
            if let Some(imposed) = plan_configure(self.size, size) {
                // The compositor chose another size (e.g. the box was sized on
                // the first output and placed on a smaller one): obey it, the
                // layout refitted inside, never painted past it.
                let e = self.scale.max(1);
                let frame = box_frame(fonts, e, &self.model);
                let layout = layout_within(imposed, &self.model, fonts.advance(e), height * e as u32, e, &frame);
                view::panel::fit(&mut self.model, &layout);
                self.layout = layout;
                self.size = imposed;
                self.imposed_size = Some(imposed);
            }
            self.configured = true;
            self.last = None;
            return true;
        }
        let OpenLauncher { scrims, pool, .. } = self;
        if let Some(s) = scrims.iter_mut().find(|s| s.layer.wl_surface() == surface)
            && let Err(e) = s.show(pool, size)
        {
            log(&format!("scrim buffer: {word}", word = alpheus_base::log::error_word(&e)));
        }
        false
    }

    /// The compositor closed a launcher surface (the caller checked `owns_surface`). True: it was the
    /// box, the launcher closes; a scrim is only forgotten.
    pub(crate) fn layer_closed(&mut self, surface: &wl_surface::WlSurface) -> bool {
        if self.box_layer.wl_surface() == surface {
            return true;
        }
        self.scrims.retain(|s| s.layer.wl_surface() != surface);
        false
    }

    /// An output went away. True: it is the box's, the launcher closes; another one only loses its scrim.
    pub(crate) fn output_gone(&mut self, output: &wl_output::WlOutput) -> bool {
        if self.output.as_ref() == Some(output) {
            return true;
        }
        self.scrims.retain(|s| s.output != *output);
        false
    }

    /// Whether a draw that waited for a buffer can be done now (a buffer was released).
    pub(crate) fn redraw_due(&self) -> bool {
        self.waiting && any_buffer_free(&self.buffers)
    }

    /// The next frame is drawn even if its rows did not change (a new theme); the scrims are transparent.
    pub(crate) fn forget_frame(&mut self) {
        self.last = None;
    }

    /// A click at `position` (logical px) of the box: the model's answer to the button.
    pub(super) fn press(&mut self, position: (f64, f64), button: Button, fonts: &mut Fonts, height: u32) -> Outcome {
        let scale = self.scale.max(1);
        let advance = fonts.advance(scale);
        self.model.set_now(Instant::now());
        let frame = box_frame(fonts, scale, &self.model);
        let cell = hit_cell(position, scale, advance, height * scale as u32, &frame, &self.layout, self.size);
        match (cell.and_then(|(column, row, eighth)| view::click::hit(&self.model, &self.layout, column, row, eighth)), button) {
            (Some(Click::Result(i)), Button::Left) => self.model.click(i, false),
            (Some(Click::Result(i) | Click::Chip(i, _)), Button::Right) => self.model.click(i, true),
            (Some(Click::Mode(m)), Button::Left) => self.model.click_mode(m),
            (Some(Click::Tab(tab)), Button::Left) => self.model.click_tab(tab),
            (Some(Click::Chip(i, k)), Button::Left) => self.model.click_chip(i, k),
            _ => Outcome::Nothing,
        }
    }
}
