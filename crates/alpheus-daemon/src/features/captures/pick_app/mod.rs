//! The colour picker's layer surface: the focused output frozen, with a zoom lens on the pointer.
//!
//! It shows the output as it was captured, a lens that follows the pointer, a swatch and the
//! `#RRGGBB` of the pixel under it.
//!
//! Never: capture anything; stay alive after its answer or draw when the pixel under the pointer did
//! not change; put a colour, a position, an output name or a key in a log line; keep a timer or a
//! thread.
//! See: docs/features/captures.md, docs/decisions.md ("A capture never touches the clipboard unless
//! it succeeded")

use super::screencopy::transform::transform_of;
use super::select_app::guarded;
use crate::shell::host::ask::OpenAsk;
use crate::wayland::{
    App,
    buffers::{Pick, any_buffer_free, pick_buffer_or_wait},
};
use alpheus_bar::input::button::{self, Button};
use alpheus_base::log::write as log;
use alpheus_captures::pick::pick_input::PickInput;
use alpheus_captures::pick::picker::Picker;
use alpheus_captures::pick::shot::Shot;
use alpheus_captures::pixels::frame::Frame;
use alpheus_captures::pixels::transform::Transform;
use alpheus_captures::steps::pick_answer::PickAnswer;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::FALLBACK_OUTPUT_SIZE;
use alpheus_paint::overlay::redraw::pool_size;
use alpheus_vocab::popup::overlay_kind::OverlayKind;
use smithay_client_toolkit::reexports::client::protocol::wl_buffer;
use smithay_client_toolkit::reexports::client::protocol::wl_output;
use smithay_client_toolkit::seat::keyboard::Keysym;
use smithay_client_toolkit::seat::pointer::PointerEventKind;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use xkeysym::key;

mod paint;
pub(crate) mod pick_close;
pub(crate) mod pick_surface;
use paint::{PickInk, paint_pointer_overlay};
use pick_close::PickClose;
use pick_surface::PickOut;
#[cfg(test)]
use {
    alpheus_captures::pick::lens::LENS,
    alpheus_common::theme::rgb::Rgb,
    paint::{paint_lens, paint_swatch},
};

const NAMESPACE: &str = "alpheus-picker";
/// Logical px thickness of the lens's and the swatch's frames.
const BORDER: u32 = 2;

/// An area of a buffer, in physical px: left, top, right, bottom (the right and bottom excluded).
type Area = (i32, i32, i32, i32);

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
            let ink = PickInk::new(fonts, roles, height * e);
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

#[cfg(test)]
mod tests;
