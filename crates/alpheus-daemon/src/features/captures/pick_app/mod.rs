//! The colour picker's layer surface: the focused output frozen as it was captured, a zoom lens that
//! follows the pointer, a swatch and the `#RRGGBB` of the pixel under it.
//!
//! Never: capture anything; stay alive after its answer or draw when the pixel under the pointer did
//! not change; put a colour, a position, an output name or a key in a log line; keep a timer or a
//! thread.
//! See: docs/features/captures.md, docs/decisions.md ("A capture never touches the clipboard unless
//! it succeeded")

use super::screencopy::transform::transform_of;
use super::select_app::{fill_rect, guarded, lay_over};
use crate::shell::host::ask::OpenAsk;
use crate::wayland::{
    App,
    buffers::{Pick, any_buffer_free, pick_buffer_or_wait},
};
use alpheus_bar::input::button::{self, Button};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed;
use alpheus_base::log::write as log;
use alpheus_captures::pick::lens::{LENS, ZOOM, lens_origin};
use alpheus_captures::pick::pick_input::PickInput;
use alpheus_captures::pick::picker::Picker;
use alpheus_captures::pick::shot::Shot;
use alpheus_captures::pick::value::{DEFAULT_FORMAT, value_text};
use alpheus_captures::pixels::frame::Frame;
use alpheus_captures::pixels::transform::Transform;
use alpheus_captures::select::label::LABEL_GAP;
use alpheus_captures::steps::pick_answer::PickAnswer;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::FALLBACK_OUTPUT_SIZE;
use alpheus_paint::overlay::cells::box_size;
use alpheus_paint::overlay::redraw::pool_size;
use alpheus_surface::paint::grid_paint::GridPaint;
use alpheus_vocab::popup::overlay_kind::OverlayKind;
use smithay_client_toolkit::reexports::client::protocol::wl_buffer;
use smithay_client_toolkit::reexports::client::protocol::wl_output;
use smithay_client_toolkit::seat::keyboard::Keysym;
use smithay_client_toolkit::seat::pointer::PointerEventKind;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use xkeysym::key;

pub(crate) mod pick_surface;
use pick_surface::PickOut;

const NAMESPACE: &str = "alpheus-picker";
/// Logical px thickness of the lens's and the swatch's frames.
const BORDER: u32 = 2;

/// An area of a buffer, in physical px: left, top, right, bottom (the right and bottom excluded).
type Area = (i32, i32, i32, i32);

/// Why the picker closed, for the log: fixed words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickClose {
    /// The colour picked, as the frame holds it.
    Picked(Rgb),
    Cancelled,
    FocusLost,
    OutputGone,
    Replaced,
    Error,
}

impl PickClose {
    fn text(self) -> &'static str {
        match self {
            PickClose::Picked(_) => "picked",
            PickClose::Cancelled => "cancelled",
            PickClose::FocusLost => "focus lost",
            PickClose::OutputGone => "output gone",
            PickClose::Replaced => "replaced",
            PickClose::Error => "error",
        }
    }

    /// What this close tells the capture: only the user's gestures are a silent cancel.
    pub(crate) fn answer(self) -> PickAnswer {
        match self {
            PickClose::Picked(colour) => PickAnswer::Colour(colour),
            PickClose::Cancelled | PickClose::FocusLost | PickClose::Replaced => PickAnswer::Cancelled,
            PickClose::OutputGone | PickClose::Error => PickAnswer::Failed,
        }
    }
}

/// Everything one open picker holds, the frozen frame included; dropped whole on close.
pub(crate) struct OpenPick {
    layer: LayerSurface,
    /// The picker's own pool, two frames of the output: dropped with it (a pool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// For each buffer drawn into, the area its overlay covers (None: none yet); a buffer not listed
    /// holds no frame yet and is painted whole.
    overlays: Vec<(wl_buffer::WlBuffer, Option<Area>)>,
    /// The overlay of the buffer committed last, the one on screen: every draw damages it too.
    committed: Option<Area>,
    /// The output it covers: the one the frame was taken of.
    output: Option<wl_output::WlOutput>,
    /// Logical size of the surface: the output's, then the configure's.
    size: (u32, u32),
    scale: i32,
    configured: bool,
    picker: Picker,
    /// The frame the capture took at open.
    shot: Shot,
    /// What the last draw showed (`draw_key`); an unchanged frame is not repainted.
    last: Option<Option<DrawKey>>,
    /// A draw found both buffers held: drawn again after the release (`pick_after_dispatch`).
    waiting: bool,
    shown_logged: bool,
    /// The generation of the capture that opened it: its answer goes to that capture only.
    capture: u64,
    /// The value's card, painted aside then laid over the frame; kept to be reused.
    card: Vec<u8>,
}

/// How a draw went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Painted {
    /// Drawn, or nothing to draw (unchanged, not configured, waiting for a buffer).
    Done,
    /// No buffer could be made.
    Failed,
}

/// What a draw shows for a pointer: the frame's pixel under it (what a click copies) and the logical
/// pixel the lens is placed by.
type DrawKey = ((i64, i64), (i32, i32));

/// What the overlay's card is drawn with: the fonts, the colours, the bar's height in pixels.
struct PickInk<'a> {
    fonts: &'a mut Fonts,
    roles: &'a Roles,
    height: u32,
}

/// The lens painted into `px` (premultiplied ARGB, `width` × `height` physical px): `cells` (row by
/// row, `LENS` a side), each a square of `cell` px, its top left at (x0, y0), framed `border` px
/// outside in `accent`; the centre cell outlined in white or black, whichever stands out from it.
/// Returns the area it covers, frame included. A buffer too small for its size is left alone.
pub(crate) fn paint_lens(
    px: &mut [u8],
    width: u32,
    height: u32,
    (x0, y0, cell): (i32, i32, u32),
    cells: &[Rgb; LENS * LENS],
    border: u32,
    accent: Rgb,
) -> Area {
    let (c, b, side) = (cell as i32, border as i32, (cell as usize * LENS) as i32);
    let area = (x0 - b, y0 - b, x0 + side + b, y0 + side + b);
    if px.len() < width as usize * height as usize * 4 {
        return area;
    }
    fill_rect(px, width, height, area, ink(accent));
    for (i, colour) in cells.iter().enumerate() {
        let (cx, cy) = (x0 + (i % LENS) as i32 * c, y0 + (i / LENS) as i32 * c);
        fill_rect(px, width, height, (cx, cy, cx + c, cy + c), ink(*colour));
    }
    // The centre cell: an outline a tenth of the cell thick, at least 1 px, inside it.
    let centre = cells[LENS * LENS / 2];
    let mark = if luminance(centre) > 127 { [0, 0, 0, 255] } else { [255, 255, 255, 255] };
    let (cx, cy) = (x0 + (LENS / 2) as i32 * c, y0 + (LENS / 2) as i32 * c);
    let t = (c / 10).max(1);
    for strip in [(cx, cy, cx + c, cy + t), (cx, cy + c - t, cx + c, cy + c), (cx, cy, cx + t, cy + c), (cx + c - t, cy, cx + c, cy + c)] {
        fill_rect(px, width, height, strip, mark);
    }
    area
}

/// The swatch: a square of `colour`, (x, y, side) in physical px, framed `border` px outside in
/// `accent`. Returns the area it covers.
pub(crate) fn paint_swatch(
    px: &mut [u8],
    width: u32,
    height: u32,
    (x, y, side): (i32, i32, u32),
    colour: Rgb,
    border: u32,
    accent: Rgb,
) -> Area {
    let (s, b) = (side as i32, border as i32);
    let area = (x - b, y - b, x + s + b, y + s + b);
    fill_rect(px, width, height, area, ink(accent));
    fill_rect(px, width, height, (x, y, x + s, y + s), ink(colour));
    area
}

/// An opaque colour in the buffer's byte order.
fn ink(Rgb(r, g, b): Rgb) -> [u8; 4] {
    [b, g, r, 255]
}

/// The colour's brightness, 0 to 255 (Rec. 601 weights, in integers).
fn luminance(Rgb(r, g, b): Rgb) -> u32 {
    (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000
}

/// The smallest area holding both; None when neither is there.
pub(crate) fn union(a: Option<Area>, b: Option<Area>) -> Option<Area> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
        (one, None) | (None, one) => one,
    }
}

/// The area a draw damages, in buffer px. Damage is counted from the buffer the compositor shows
/// now, the last one committed, which is the other buffer when two alternate: a buffer not painted
/// yet (`before` None) is damaged whole; else the overlay it wipes (`before`), the overlay on screen
/// (`committed`) and the one drawn. Without `committed`, a compositor that uploads only the damaged
/// region would keep the lens of the buffer in between on screen.
pub(crate) fn damage(before: Option<Option<Area>>, committed: Option<Area>, drawn: Option<Area>, whole: Area) -> Option<Area> {
    match before {
        None => Some(whole),
        Some(wiped) => union(union(wiped, committed), drawn),
    }
}

/// The draw key of `pointer` (None before the pointer came): a redraw is skipped only while it stays
/// the same, so the lens always shows the pixel a click would copy, whatever the scale.
pub(crate) fn draw_key(shot: &Shot, pointer: Option<(f64, f64)>) -> Option<DrawKey> {
    let (x, y) = pointer?;
    Some((shot.under((x, y)), (x.floor() as i32, y.floor() as i32)))
}

/// The model's input for a key; None for any key the picker does not answer to.
pub(crate) fn pick_key(sym: Keysym) -> Option<PickInput> {
    match sym.raw() {
        key::Escape => Some(PickInput::Cancel),
        key::Return | key::KP_Enter => Some(PickInput::Pick),
        _ => None,
    }
}

/// The model's input for a pointer event on the surface; None for events it has no use for.
pub(crate) fn pick_pointer_input(kind: &PointerEventKind, position: (f64, f64)) -> Option<PickInput> {
    match kind {
        PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Some(PickInput::Motion(position.0, position.1)),
        PointerEventKind::Press { button, .. } => match button::button(*button) {
            Some(Button::Left) => Some(PickInput::Pick),
            Some(Button::Right) => Some(PickInput::Cancel),
            _ => None,
        },
        _ => None,
    }
}

impl App {
    /// Opens the picker over the output capture `generation` took `frame` of. The launcher, the pad,
    /// the selector and any popup go first (the host closes them). A picker that cannot open fails the capture (critical);
    /// the frame goes with it.
    pub(crate) fn pick_open(&mut self, frame: Frame, generation: u64) {
        let output = self.capture.output();
        let info = output.as_ref().and_then(|o| self.outputs.info(o));
        let scale = info.as_ref().map_or(1, |i| i.scale_factor).max(1);
        let logical = info.as_ref().and_then(|i| i.logical_size).map(|(w, h)| (w.max(1) as u32, h.max(1) as u32));
        let transform = info.as_ref().map_or(Transform::Normal, |i| transform_of(i.transform));
        let size = logical.unwrap_or(FALLBACK_OUTPUT_SIZE);
        let bytes = (size.0 * scale as u32) as usize * (size.1 * scale as u32) as usize * 4;
        let Ok(pool) = SlotPool::new(pool_size(bytes, 0).max(4096), &self.shm) else {
            log("capture: no shared buffer, picker not opened");
            drop(frame);
            self.capture_picked(generation, PickAnswer::Failed);
            return;
        };
        // The pool is made: a refusal closes nothing. The host closes what this must not share the screen with: a picker
        // still open (a capture reset that missed it: an older capture's, its answer ignored by the flow), the
        // launcher, the pad, the selector and any popup.
        if !self.ask_open_now(OpenAsk::Overlay(OverlayKind::Pick)) {
            log("capture: picker not opened");
            drop(frame);
            self.capture_picked(generation, PickAnswer::Failed);
            return;
        }
        let c = self.hover.cancel();
        self.hover_apply(c);
        let shot = Shot::new(frame, logical, scale, transform);
        let qh = self.qh.clone();
        let surface = self.compositor.create_surface(&qh);
        let layer = self.layers.create_layer_surface(&qh, surface, Layer::Overlay, Some(NAMESPACE), output.as_ref());
        // Anchored on the four edges with no size: the output's own. Exclusive zone -1: over the
        // bar, which is in the frame and may be picked from.
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_size(0, 0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        self.pick.set(OpenPick {
            layer,
            pool,
            buffers: Vec::new(),
            overlays: Vec::new(),
            committed: None,
            output,
            size,
            scale,
            configured: false,
            picker: Picker::default(),
            shot,
            last: None,
            waiting: false,
            shown_logged: false,
            capture: generation,
            card: Vec::new(),
        });
        log("capture: picker opened");
    }

    /// Runs a picker entry point and maps what it answers; a panic closes it (a failure of its
    /// capture), the bar goes on.
    pub(crate) fn pick_guarded(&mut self, what: &str, f: impl FnOnce(&mut App) -> PickOut) {
        if let Some(out) = guarded(what, || f(self)) {
            self.map_pick(out);
            return;
        }
        let closed = guarded("close", || self.pick.close(PickClose::Error));
        self.map_pick(closed.unwrap_or(PickOut::Nothing));
        // The close may itself have failed after taking the picker: the flow is answered anyway
        // (it ignores the answer once the capture has ended), so a pick never waits for ever.
        let generation = self.capture.generation();
        self.capture_picked(generation, PickAnswer::Failed);
    }
}

impl OpenPick {
    /// Dropped, and what came of it (`PickClose::answer`): a colour, a cancel or a failure, for the
    /// capture it answers.
    fn closed(self, reason: PickClose) -> PickOut {
        let capture = self.capture;
        drop(self);
        log(&format!("capture: picker closed ({})", reason.text()));
        PickOut::Closed { answer: reason.answer(), capture }
    }

    /// Dropped without an answer: the capture's own reset must not re-enter the flow.
    fn discarded(self) -> PickOut {
        drop(self);
        log("capture: picker closed (reset)");
        PickOut::Dropped
    }

    /// A draw that waited for a buffer can be done once one is free.
    fn redraw_due(&self) -> bool {
        self.waiting && any_buffer_free(&self.buffers)
    }

    /// Paints the next frame; false when no buffer could be made (the picker then ends as a failure).
    fn drawn(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) -> bool {
        let done = self.paint(fonts, roles, height) != Painted::Failed;
        if !done {
            log("capture: picker could not draw");
        }
        done
    }

    /// Paints and commits the next frame of the picker; `Failed` when no buffer could be made.
    fn paint(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) -> Painted {
        let open = self;
        if !open.configured {
            return Painted::Done;
        }
        let pointer = open.picker.pointer();
        let shown = draw_key(&open.shot, pointer);
        if open.last == Some(shown) {
            open.waiting = false;
            return Painted::Done;
        }
        let e = open.scale.max(1) as u32;
        let (w, h) = (open.size.0 * e, open.size.1 * e);
        let OpenPick { buffers, pool, layer, waiting, card, shot, size, overlays, committed, .. } = open;
        let used = match pick_buffer_or_wait(buffers, pool, w, h) {
            Pick::Buffer(i) => i,
            Pick::Wait => {
                *waiting = true;
                return Painted::Done;
            }
            Pick::Failed => return Painted::Failed,
        };
        *waiting = false;
        // The overlays of buffers gone (a resize, a third one dropped) are forgotten with them.
        overlays.retain(|(b, _)| buffers.iter().any(|(kept, _, _)| kept.wl_buffer() == b));
        let Some((buffer, _, _)) = buffers.get(used) else { return Painted::Done };
        let Some(px) = buffer.canvas(pool) else {
            log("capture: picker buffer unexpectedly busy");
            return Painted::Done;
        };
        let whole = (0, 0, w as i32, h as i32);
        // What this buffer showed before: the frame and an overlay to wipe, or nothing yet.
        let before = overlays.iter().find(|(b, _)| b == buffer.wl_buffer()).map(|(_, area)| *area);
        match before {
            None => shot.paint(px, w, h, e, whole),
            Some(Some(area)) => shot.paint(px, w, h, e, area),
            Some(None) => {}
        }
        let mut drawn = None;
        if let (Some(at), Some((_, at_px))) = (pointer, shown) {
            let ink = PickInk { fonts, roles, height: height * e };
            drawn = paint_pointer_overlay(px, (w, h, e), (*size, at, at_px), (shot, card), ink);
        }
        let damaged = damage(before, *committed, drawn, whole);
        let surface = layer.wl_surface();
        surface.set_buffer_scale(e as i32);
        if let Some((x0, y0, x1, y1)) = damaged {
            surface.damage_buffer(x0, y0, x1 - x0, y1 - y0);
        }
        // The buffer holds the new overlay now, attached or not: recorded first, so an attach that
        // fails never leaves the old area listed for the next draw into it to wipe.
        let mark = buffer.wl_buffer().clone();
        overlays.retain(|(b, _)| b != &mark);
        overlays.push((mark, drawn));
        if buffer.attach_to(surface).is_err() {
            return Painted::Done;
        }
        layer.commit();
        *committed = drawn;
        open.last = Some(shown);
        if !open.shown_logged {
            open.shown_logged = true;
            log("capture: picker shown");
        }
        Painted::Done
    }
}

/// Paints the lens, the swatch and the colour card at the pointer into `px` (`w` by `h` pixels at
/// scale `e`); the area they cover. `card` is the scratch the colour text is painted aside in.
fn paint_pointer_overlay(
    px: &mut [u8],
    (w, h, e): (u32, u32, u32),
    (size, at, (px_x, px_y)): ((u32, u32), (f64, f64), (i32, i32)),
    (shot, card): (&Shot, &mut Vec<u8>),
    ink: PickInk,
) -> Option<Area> {
    let PickInk { fonts, roles, height } = ink;
    let colour = shot.colour_at(at);
    let cells = shot.lens(at);
    // The card: the launcher's frame and colours around the `#RRGGBB` text, painted aside.
    let text = value_text(colour, DEFAULT_FORMAT);
    let columns = text_width(&text) + 2;
    let mut grid = Grid::empty(text_width(&text));
    grid.write(0, text_width(&text), &text, Style::NORMAL);
    let boxed = boxed::padded(&[grid]);
    let scale = e as i32;
    let advance = fonts.advance(scale);
    let frame = fonts.frame(scale);
    let (lw, lh) = box_size(columns, 1, advance, height, scale, &frame);
    let (cw, ch) = (lw * e, lh * e);
    card.clear();
    card.resize(cw as usize * ch as usize * 4, 0);
    fonts.paint_boxed(&boxed, roles, card, cw, ch, height, scale, FrameInk::Border);
    // The block: the lens, and under it the swatch (as tall as the card) and the card.
    let lens = LENS as u32 * ZOOM;
    let gap = LABEL_GAP as u32;
    let block = (lens.max(lh + gap + lw), lens + gap + lh);
    let (ox, oy) = lens_origin((px_x, px_y), block, size);
    let (pe, ie) = (e as i32, (lens + gap) as i32);
    let lens_area = paint_lens(px, w, h, (ox * pe, oy * pe, ZOOM * e), &cells, BORDER * e, roles.accent);
    let swatch = paint_swatch(px, w, h, (ox * pe, (oy + ie) * pe, lh * e), colour, BORDER * e, roles.accent);
    let card_at = ((ox + (lh + gap) as i32) * pe, (oy + ie) * pe);
    lay_over(px, w, h, card, cw, ch, card_at);
    let card_area = (card_at.0, card_at.1, card_at.0 + cw as i32, card_at.1 + ch as i32);
    union(union(Some(lens_area), Some(swatch)), Some(card_area))
}

#[cfg(test)]
mod tests;
