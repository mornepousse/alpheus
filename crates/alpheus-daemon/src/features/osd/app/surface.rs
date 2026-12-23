//! The OSD's Wayland side: the pill's surface and how a row reaches it (the leaf is `app/mod.rs`).
//!
//! Never:
//! - take a click: the input region is empty, and if it cannot be made nothing is shown;
//! - write brightness, or read the backlight outside the verb (`backlight.rs` reads it once, on
//!   request; the quick panel reads it too, for its own brightness row, in `quick/app/mod.rs`);
//! - run a command or write to the compositor (guardrails check the OSD's files);
//! - write a log line per change: one when the surface appears and one when it goes.
//!
//! See: docs/features/osd.md and
//! docs/decisions.md ("The OSD pill is an Overlay surface with an empty input region, made on
//! show", "The pill follows the focused output only when its content changes", "The OSD logs once
//! when its surface appears and once when it goes").

use super::{OsdApp, Place, place};
use crate::features::notify::focused_output;
use crate::features::notify::{bubble_holds, bubble_start_scale};
use crate::features::osd::{Pill, rows};
use crate::list::Boxed;
use crate::painter::{Fonts, FrameInk, GridPaint};
use crate::shell::popup::box_size;
use crate::wayland::{App, pick_buffer};
use alpheus_base::log::write as log;
use alpheus_common::theme::Roles;
use alpheus_paint::overlay::{Redraw, plan_configure, plan_redraw};
use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use std::time::Instant;

/// The layer surface's namespace: what the compositor's rules (blur, for example) can match.
const NAMESPACE: &str = "alpheus-osd";

impl OsdApp {
    /// Where `boxed` goes on the surface shown now (`app::place` decides), `focused` the focused output's name.
    pub(crate) fn placement(&self, boxed: &Boxed, focused: Option<&str>) -> Place {
        place(self.open.as_ref().map(|o| (&o.boxed, o.output_name.as_deref())), boxed, focused)
    }

    /// A change on the open pill: counted; repainted only when its row differs. `height`: the
    /// bar's row height, which sizes the pill.
    pub(crate) fn update(&mut self, boxed: Boxed, fonts: &mut Fonts, height: u32) {
        let Some(open) = self.open.as_mut() else { return };
        open.shown = open.shown.saturating_add(1);
        if open.boxed == boxed {
            return;
        }
        let scale = open.scale;
        open.boxed = boxed.clone();
        let size = pill_size(fonts, height, &boxed, scale);
        self.resize(size);
    }

    /// A new size is asked (its configure draws), the same one is drawn after the dispatch pass
    /// (`flush_osd`: a burst of changes paints once), nothing before the first configure.
    fn resize(&mut self, wanted: (u32, u32)) {
        let Some(open) = self.open.as_mut() else { return };
        match plan_redraw(open.size, wanted, open.configured) {
            Redraw::Resize(w, h) => {
                open.size = (w, h);
                open.layer.set_size(w, h);
                open.layer.commit();
                open.last = None;
            }
            // `open.boxed` differs from `open.last`: `draw` paints it once the pass is over.
            Redraw::Draw => {}
            Redraw::Wait => open.layer.commit(),
        }
    }

    /// Paints the row as a boxed surface (the popups' pixel frame, on `popup_bg`). An unchanged row
    /// commits nothing, so it is cheap to call after every dispatch pass (`flush_osd`), and a
    /// no-op at rest (no pill). `height`: the bar's row height.
    pub(crate) fn draw(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        let Some(open) = self.open.as_mut() else { return };
        // Nothing is drawn before the compositor's first configure, nor for the row already shown.
        if !open.configured || open.last.as_ref() == Some(&open.boxed) {
            return;
        }
        let e = open.scale.max(1);
        let ue = e as u32;
        // The buffer's size in pixels: the logical size times the scale.
        let (w, h) = (open.size.0 * ue, open.size.1 * ue);
        // The same trick for the parts of the open pill: the buffers, the pool and the layer are
        // used together below while `boxed` is only read.
        let OpenOsd { buffers, pool, layer, boxed, .. } = open;
        // `pick_buffer` gives the index of the buffer to paint into, allocating from the pool when
        // it has to; None when the allocation fails (it logs that).
        let Some(used) = pick_buffer(buffers, pool, w, h) else { return };
        let Some(px) = buffers[used].0.canvas(pool) else {
            log(&format!("osd buffer {w}×{h}: unexpectedly busy"));
            return;
        };
        // All transparent first: the frame and the text are drawn over nothing.
        px.fill(0);
        fonts.paint_boxed(boxed, roles, px, w, h, height * ue, e, FrameInk::Border);
        let surface = layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        layer.commit();
        open.last = Some(open.boxed.clone());
    }

    /// Drops the surface, if there is one, and logs `why` and how many changes it showed.
    pub(crate) fn drop_surface(&mut self, why: &str) {
        let Some(open) = self.open.take() else { return };
        let shown = open.shown;
        // Dropping the pill destroys its layer surface, its buffers and its pool together.
        drop(open);
        log(&format!("osd surface dropped ({why}, {shown} shown)"));
        // The pool and its buffers: give the pages back.
        crate::memory::release_memory();
    }

    /// Whether `surface` is the pill's (checked by identity, before the bar's own handling).
    pub(crate) fn owns(&self, surface: &wl_surface::WlSurface) -> bool {
        match self.open.as_ref() {
            Some(open) => open.layer.wl_surface() == surface,
            None => false,
        }
    }

    /// The pill's configure (the caller checked `owns`): an imposed size is obeyed, then drawn.
    pub(crate) fn configured(&mut self, size: (u32, u32), fonts: &mut Fonts, roles: &Roles, height: u32) {
        let Some(open) = self.open.as_mut() else { return };
        // `plan_configure` gives the size the configure imposes when it is not the one asked (a 0
        // dimension means the client's choice).
        if let Some(imposed) = plan_configure(open.size, size) {
            open.size = imposed;
        }
        open.configured = true;
        open.last = None;
        self.draw(fonts, roles, height);
    }

    /// The compositor closed the pill (its output going, or its own reasons): hidden, never
    /// reopened; the next change shows a new one.
    pub(crate) fn layer_closed(&mut self, handle: Option<&LoopHandle<'static, App>>) {
        self.hidden();
        self.drop_surface("closed by the compositor");
        self.sync(handle, osd_expire);
    }

    /// An output went away: the pill on it is hidden and dropped (it is transient: never moved).
    pub(crate) fn output_gone(&mut self, output: &wl_output::WlOutput, handle: Option<&LoopHandle<'static, App>>) {
        let on_that_output = match self.open.as_ref() {
            Some(open) => bubble_holds(open.output.as_ref(), output),
            None => false,
        };
        if !on_that_output {
            return;
        }
        self.hidden();
        self.drop_surface("output gone");
        self.sync(handle, osd_expire);
    }

    /// A scale change of the pill's surface: sized and drawn again at the new scale; false: not ours.
    pub(crate) fn rescale(&mut self, surface: &wl_surface::WlSurface, factor: i32, fonts: &mut Fonts, height: u32) -> bool {
        if !self.owns(surface) {
            return false;
        }
        // `true` below says the surface is the pill's even when there is nothing to do.
        let Some(open) = self.open.as_ref() else { return true };
        let (boxed, scale) = (open.boxed.clone(), open.scale);
        // The same factor leaves the surface as it is. Without this the output would be the same
        // (same size, same row), at the cost of one more resize and frame.
        if scale == factor {
            return true;
        }
        let size = pill_size(fonts, height, &boxed, factor);
        if let Some(open) = self.open.as_mut() {
            open.scale = factor;
            open.last = None;
        }
        self.resize(size);
        true
    }

    /// A restyle or a theme change: the shown pill painted again with the current roles.
    pub(crate) fn repaint(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if let Some(open) = self.open.as_mut() {
            open.last = None;
        }
        self.draw(fonts, roles, height);
    }
}
/// The pill's logical size at `scale`: its cells plus the frame's room (`popup::box_size`).
/// `height`: the bar's row height.
fn pill_size(fonts: &mut Fonts, height: u32, boxed: &Boxed, scale: i32) -> (u32, u32) {
    // A scale below 1 is read as 1. `e as u32` is safe after that: `e` is positive.
    let e = scale.max(1);
    let (columns, rows) = boxed.cells();
    let row_height = height * e as u32;
    let advance = fonts.advance(e);
    let frame = fonts.frame(e);
    let (w, h) = box_size(columns, rows, advance, row_height, e, &frame);
    (w.max(1), h.max(1))
}

/// The timer fired (calloop callback; its source is dropped): the leaf expires the pill at the
/// real time, never before the deadline it was armed for; a later change moved the deadline, which
/// `map_osd`'s sync arms again.
pub(crate) fn osd_expire(app: &mut App, deadline: Instant) {
    let out = app.osd.expire(Instant::now().max(deadline));
    app.map_osd(out);
}

/// Everything the shown pill holds; dropped whole when it hides.
pub(super) struct OpenOsd {
    layer: LayerSurface,
    /// Its own pool: dropped with the pill (a SlotPool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// The row shown, and the logical size asked or imposed.
    boxed: Boxed,
    size: (u32, u32),
    /// Some: the focused output, found by name; None: the compositor's choice.
    output: Option<wl_output::WlOutput>,
    output_name: Option<String>,
    scale: i32,
    configured: bool,
    /// The row last committed: an unchanged one is not repainted.
    last: Option<Boxed>,
    /// Changes shown on this surface (a held key: many), logged when it goes.
    shown: u32,
}

impl App {
    /// The surface follows the leaf's row: updated in place, made on the focused output, or moved
    /// (dropped, made again) when its content changed and the focus moved.
    pub(crate) fn osd_row(&mut self, boxed: Boxed, what: &str) {
        let (_, focused) = focused_output(&self.bar.compositor, &self.outputs);
        match self.osd.placement(&boxed, focused.as_deref()) {
            Place::Update => self.osd.update(boxed, &mut self.fonts, self.bar.config.height),
            Place::Move => {
                self.osd.drop_surface("focus moved");
                self.osd_create(boxed, what);
            }
            Place::Create => self.osd_create(boxed, what),
        }
    }

    /// Makes the surface for `boxed` and logs `what` it shows; nothing is made when the input region
    /// or the pool cannot be.
    fn osd_create(&mut self, boxed: Boxed, what: &str) {
        // Made first: without an (empty) input region the pill would take every click, so it is
        // not shown at all.
        let region = match Region::new(&self.compositor) {
            Ok(r) => r,
            Err(e) => {
                log(&format!("osd: input region: {word}, not shown", word = alpheus_base::log::error_word(&e)));
                return;
            }
        };
        let (output, output_name) = focused_output(&self.bar.compositor, &self.outputs);
        let scale = bubble_start_scale(output.as_ref().and_then(|o| self.outputs.info(o)).map(|i| i.scale_factor));
        let size = pill_size(&mut self.fonts, self.bar.config.height, &boxed, scale);
        // Two buffers' worth of 4-byte pixels at the buffer's scale, and never under 4096 bytes.
        let k = scale as usize;
        let bytes = (size.0 as usize * k) * (size.1 as usize * k) * 4;
        let pool = match SlotPool::new((2 * bytes).max(4096), &self.shm) {
            Ok(p) => p,
            Err(e) => {
                log(&format!("osd: no shared buffer ({word}), not shown", word = alpheus_base::log::error_word(&e)));
                return;
            }
        };
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layers.create_layer_surface(&self.qh, surface, Layer::Overlay, Some(NAMESPACE), output.as_ref());
        // Bottom only: no left or right anchor centres it. Zone 0: windows do not move for it.
        layer.set_anchor(Anchor::BOTTOM);
        // `[osd] margin` is at most 400 (checked when the config is read), so it always fits an
        // `i32`; 0 stands for the impossible case.
        layer.set_margin(0, 0, i32::try_from(self.bar.config.osd.margin).unwrap_or(0), 0);
        layer.set_exclusive_zone(0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(size.0, size.1);
        // Empty: copied by the request, so the region may be dropped right after.
        // (An empty region means no point of the surface takes a pointer event.)
        layer.set_input_region(Some(region.wl_region()));
        layer.commit();
        let place = output_name.as_deref().unwrap_or("the compositor's choice of output");
        log(&format!("osd surface on {place}: {what}"));
        self.osd.open = Some(OpenOsd {
            layer,
            pool,
            buffers: Vec::new(),
            boxed,
            size,
            output,
            output_name,
            scale,
            configured: false,
            last: None,
            shown: 1,
        });
    }
}

/// The height, in logical px, of the OSD's one-row pill at `scale`: the voice pill sits above its place.
pub(crate) fn pill_height(app: &mut App, scale: i32) -> u32 {
    let one_row = rows(&Pill::Brightness(0), app.bar.config.osd.width);
    pill_size(&mut app.fonts, app.bar.config.height, &one_row, scale).1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::osd::Pill;
    use std::time::Duration;

    #[test]
    fn a_closed_layer_hides_the_pill_and_arms_nothing() {
        let mut osd = OsdApp::new();
        osd.model.show(Pill::Brightness(40), Instant::now(), Duration::from_secs(2));
        assert!(osd.model.shown().is_some());
        osd.layer_closed(None);
        assert!(osd.model.shown().is_none(), "hidden, never reopened");
        assert!(!osd.timer.is_armed(), "nothing armed once nothing shows");
    }
}
