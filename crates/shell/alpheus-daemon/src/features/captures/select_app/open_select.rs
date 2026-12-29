//! What one open area selector holds (its layer surface, its frames and its selection), and how it
//! draws itself. Dropped whole on close; `SelectSurface` holds it, or nothing.
//!
//! Never: keep a timer or a thread, or put a geometry in a log line.
//! See: docs/features/captures.md

use super::select_surface::SelectOut;
use super::{BORDER, SelectClose, lay_over, paint_dim};
use crate::wayland::buffers::{Pick, any_buffer_free, pick_buffer_or_wait};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed;
use alpheus_base::log::write as log;
use alpheus_captures::pixels::rect::Rect;
use alpheus_captures::select::label::label_origin;
use alpheus_captures::select::sel_input::SelInput;
use alpheus_captures::select::sel_state::SelState;
use alpheus_captures::select::selection::Selection;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::box_size;
use alpheus_surface::paint::grid_paint::GridPaint;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::LayerSurface;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

/// Everything one open selector holds; dropped whole on close.
pub(super) struct OpenSelect {
    layer: LayerSurface,
    /// The selector's own pool, two frames of the output: dropped with it (a pool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// The output it covers: the focused one, or the compositor's choice.
    output: Option<wl_output::WlOutput>,
    /// Logical size of the surface: the output's, then the configure's.
    size: (u32, u32),
    scale: i32,
    configured: bool,
    selection: Selection,
    /// The rectangle and label last drawn: an unchanged frame is not repainted.
    last: Option<Option<Rect>>,
    /// A draw found both buffers held: drawn again after the release (`after_dispatch`).
    waiting: bool,
    shown_logged: bool,
    /// The generation of the capture that opened it (`Step::Select`); None for the debug verb's.
    /// Its answer goes to that capture only: a selector left open by a capture that was reset is
    /// never taken for the next one's.
    capture: Option<u64>,
    /// The label's card, painted aside then laid over the frame; kept to be reused.
    card: Vec<u8>,
}

impl OpenSelect {
    /// A selector on `layer`, covering `output` of logical `size` at `scale`, for the capture
    /// `capture` (None: the debug verb's).
    pub(super) fn new(
        layer: LayerSurface,
        pool: SlotPool,
        output: Option<wl_output::WlOutput>,
        (size, scale): ((u32, u32), i32),
        capture: Option<u64>,
    ) -> OpenSelect {
        OpenSelect {
            layer,
            pool,
            buffers: Vec::new(),
            output,
            size,
            scale,
            configured: false,
            selection: Selection::new(size.0, size.1),
            last: None,
            waiting: false,
            shown_logged: false,
            capture,
            card: Vec::new(),
        }
    }

    /// Dropped, and what came of it (`SelectClose::answer`): an area, a cancel or a failure, for the
    /// capture it answers.
    pub(super) fn closed(self, reason: SelectClose) -> SelectOut {
        let (output, capture) = (self.output.clone(), self.capture);
        drop(self);
        log(&format!("capture: selector closed ({})", reason.text()));
        SelectOut::Finished { output, answer: reason.answer(), capture }
    }

    pub(super) fn owns(&self, surface: &wl_surface::WlSurface) -> bool {
        self.layer.wl_surface() == surface
    }

    pub(super) fn covers(&self, output: &wl_output::WlOutput) -> bool {
        self.output.as_ref() == Some(output)
    }

    /// The model's answer to `input`.
    pub(super) fn apply(&mut self, input: SelInput) -> SelState {
        self.selection.apply(input)
    }

    /// A configure for the surface: the size the compositor gave is the output's (0: kept).
    pub(super) fn configure(&mut self, size: (u32, u32), fonts: &mut Fonts, roles: &Roles, height: u32) {
        let granted = (if size.0 == 0 { self.size.0 } else { size.0 }, if size.1 == 0 { self.size.1 } else { size.1 });
        if granted != self.size {
            self.size = granted;
            self.selection = Selection::new(granted.0, granted.1);
        }
        self.configured = true;
        self.last = None;
        self.draw(fonts, roles, height);
    }

    /// A scale change of the surface: drawn again when it differs.
    pub(super) fn rescale(&mut self, factor: i32, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if self.scale != factor {
            self.scale = factor;
            self.last = None;
            self.draw(fonts, roles, height);
        }
    }

    /// Once per pass of the loop: a draw that waited for a buffer is done once one is free.
    pub(super) fn after_dispatch(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if self.waiting && any_buffer_free(&self.buffers) {
            self.draw(fonts, roles, height);
        }
    }

    /// Drawn even if nothing changed (a new theme).
    pub(super) fn repaint(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        self.last = None;
        self.draw(fonts, roles, height);
    }

    /// Draws the dim, the selection and its label into a free buffer and commits it; nothing
    /// when unchanged, or when both buffers are held (`waiting`).
    pub(super) fn draw(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if !self.configured {
            return;
        }
        let rect = self.selection.rect();
        if self.last == Some(rect) {
            self.waiting = false;
            return;
        }
        let e = self.scale.max(1) as u32;
        let (w, h) = (self.size.0 * e, self.size.1 * e);
        let OpenSelect { buffers, pool, layer, waiting, card, selection, size, .. } = self;
        let used = match pick_buffer_or_wait(buffers, pool, w, h) {
            Pick::Buffer(i) => i,
            Pick::Wait => {
                *waiting = true;
                return;
            }
            Pick::Failed => return,
        };
        *waiting = false;
        let Some((buffer, _, _)) = buffers.get(used) else { return };
        let Some(px) = buffer.canvas(pool) else {
            log("capture: selector buffer unexpectedly busy");
            return;
        };
        let physical = rect.map(|r| (r.x * e as i32, r.y * e as i32, r.width * e, r.height * e));
        paint_dim(px, w, h, physical, BORDER * e, roles.accent);
        if let (Some(r), Some(text)) = (rect, selection.label()) {
            let (cw, ch, (lw, lh)) = paint_card(card, fonts, roles, &text, e, height * e);
            let (ox, oy) = label_origin(r, (lw, lh), *size);
            lay_over(px, w, h, card, cw, ch, (ox * e as i32, oy * e as i32));
        }
        let surface = layer.wl_surface();
        surface.set_buffer_scale(e as i32);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffer.attach_to(surface).is_err() {
            return;
        }
        layer.commit();
        self.last = Some(rect);
        if !self.shown_logged {
            self.shown_logged = true;
            log("capture: selector shown");
        }
    }
}

/// The label's card: the launcher's frame and colours around `text`, painted aside into `card`.
/// Returns the card's physical size and its logical size.
fn paint_card(card: &mut Vec<u8>, fonts: &mut Fonts, roles: &Roles, text: &str, e: u32, height: u32) -> (u32, u32, (u32, u32)) {
    let columns = text_width(text) + 2;
    let mut grid = Grid::empty(text_width(text));
    grid.write(0, text_width(text), text, Style::NORMAL);
    let boxed = boxed::padded(&[grid]);
    let scale = e as i32;
    let advance = fonts.advance(scale);
    let frame = fonts.frame(scale);
    let (lw, lh) = box_size(columns, 1, advance, height, scale, &frame);
    let (cw, ch) = (lw * e, lh * e);
    card.clear();
    card.resize(cw as usize * ch as usize * 4, 0);
    fonts.paint_boxed(&boxed, roles, card, cw, ch, height, scale, FrameInk::Border);
    (cw, ch, (lw, lh))
}
