//! The area selector's layer surface: a live dim over the focused output, the rubber band, a size
//! label and the keys.
//!
//! Never: capture anything; stay alive after its answer or draw when nothing changed; put a
//! geometry, an output name or a key in a log line; keep a timer or a thread.
//! See: docs/features/captures.md

use crate::shell::host::OpenAsk;
use crate::wayland::App;
use alpheus_bar::input::button::{self, Button};
use alpheus_bar::state::feed::Feed;
use alpheus_base::log::write as log;
use alpheus_captures::pixels::rect::Rect;
use alpheus_captures::select::sel_input::SelInput;
use alpheus_captures::select::sel_key::SelKey;
use alpheus_captures::steps::selector_answer::SelectorAnswer;
use alpheus_common::theme::rgb::Rgb;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_paint::overlay::cells::FALLBACK_OUTPUT_SIZE;
use alpheus_paint::overlay::redraw::pool_size;
use alpheus_surface::keys::Mods;
use alpheus_vocab::popup::overlay_kind::OverlayKind;
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::reexports::client::protocol::wl_output;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::seat::keyboard::Keysym;
use smithay_client_toolkit::seat::pointer::{CursorIcon, PointerEventKind, ThemedPointer};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shm::slot::SlotPool;
use xkeysym::key;

mod open_select;
mod select_surface;
use open_select::OpenSelect;
pub(crate) use select_surface::{SelectOut, SelectSurface};

const NAMESPACE: &str = "alpheus-selector";
/// Opacity of the dim, out of 255: a quarter.
const DIM_ALPHA: u8 = 64;
/// Logical px thickness of the border around the selection.
const BORDER: u32 = 2;

/// Why the selector closed, for the log: fixed words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectClose {
    /// The selection, as the model gave it.
    Done(Rect),
    Cancelled,
    FocusLost,
    OutputGone,
    Replaced,
    Error,
}

impl SelectClose {
    fn text(self) -> &'static str {
        match self {
            SelectClose::Done(_) => "done",
            SelectClose::Cancelled => "cancelled",
            SelectClose::FocusLost => "focus lost",
            SelectClose::OutputGone => "output gone",
            SelectClose::Replaced => "replaced",
            SelectClose::Error => "error",
        }
    }

    /// What this close tells a capture: only the user's gestures are a silent cancel.
    pub(crate) fn answer(self) -> SelectorAnswer {
        match self {
            SelectClose::Done(rect) => SelectorAnswer::Area(rect),
            SelectClose::Cancelled | SelectClose::FocusLost | SelectClose::Replaced => SelectorAnswer::Cancelled,
            SelectClose::OutputGone | SelectClose::Error => SelectorAnswer::Failed,
        }
    }
}

/// Dim, selection, border and label painted into `px`, a premultiplied ARGB buffer of
/// `width` × `height` physical px. `area` is the selection in physical px (x, y, width, height).
pub(crate) fn paint_dim(px: &mut [u8], width: u32, height: u32, area: Option<(i32, i32, u32, u32)>, border: u32, accent: Rgb) {
    if px.len() < width as usize * height as usize * 4 {
        return; // inconsistent buffer: do nothing rather than panic
    }
    // Black at a quarter: premultiplied, so only the alpha byte is not zero.
    for pixel in px.as_chunks_mut::<4>().0 {
        *pixel = [0, 0, 0, DIM_ALPHA];
    }
    let Some((x, y, w, h)) = area else { return };
    let (x1, y1) = (x.saturating_add(w as i32), y.saturating_add(h as i32));
    let b = border as i32;
    let Rgb(r, g, bl) = accent;
    let ink = [bl, g, r, 0xff];
    // Four strips just outside the selection, so the captured pixels carry no ink of ours.
    let strips = [(x - b, y - b, x1 + b, y), (x - b, y1, x1 + b, y1 + b), (x - b, y, x, y1), (x1, y, x1 + b, y1)];
    fill_rect(px, width, height, (x, y, x1, y1), [0; 4]);
    for strip in strips {
        fill_rect(px, width, height, strip, ink);
    }
}

/// `value` over the pixels of the rectangle (x0, y0, x1, y1), clipped to the buffer.
pub(crate) fn fill_rect(px: &mut [u8], width: u32, height: u32, (x0, y0, x1, y1): (i32, i32, i32, i32), value: [u8; 4]) {
    let (x0, x1) = (x0.clamp(0, width as i32) as usize, x1.clamp(0, width as i32) as usize);
    let (y0, y1) = (y0.clamp(0, height as i32) as usize, y1.clamp(0, height as i32) as usize);
    if x0 >= x1 {
        return;
    }
    for row in y0..y1 {
        let start = (row * width as usize + x0) * 4;
        for pixel in px[start..start + (x1 - x0) * 4].as_chunks_mut::<4>().0 {
            *pixel = value;
        }
    }
}

/// `src` (`sw` × `sh`, premultiplied) laid over `dst` (`dw` × `dh`) with its top left at (x, y),
/// clipped to `dst`: the "over" operator, which keeps an opaque source exactly as it is.
pub(crate) fn lay_over(dst: &mut [u8], dw: u32, dh: u32, src: &[u8], sw: u32, sh: u32, (x, y): (i32, i32)) {
    if dst.len() < dw as usize * dh as usize * 4 || src.len() < sw as usize * sh as usize * 4 {
        return;
    }
    for sy in 0..sh as i32 {
        let ty = y + sy;
        if ty < 0 || ty >= dh as i32 {
            continue;
        }
        for sx in 0..sw as i32 {
            let tx = x + sx;
            if tx < 0 || tx >= dw as i32 {
                continue;
            }
            let s = (sy as usize * sw as usize + sx as usize) * 4;
            let d = (ty as usize * dw as usize + tx as usize) * 4;
            let inverse = 255 - u32::from(src[s + 3]);
            for k in 0..4 {
                let over = u32::from(src[s + k]) + (u32::from(dst[d + k]) * inverse + 127) / 255;
                dst[d + k] = over.min(255) as u8;
            }
        }
    }
}

/// The key a keysym is to the selector; None for any other key.
pub(crate) fn sel_key(sym: Keysym) -> Option<SelKey> {
    match sym.raw() {
        key::Escape => Some(SelKey::Escape),
        key::Return | key::KP_Enter => Some(SelKey::Enter),
        key::Left => Some(SelKey::Left),
        key::Right => Some(SelKey::Right),
        key::Up => Some(SelKey::Up),
        key::Down => Some(SelKey::Down),
        key::space => Some(SelKey::SpaceDown),
        _ => None,
    }
}

/// The model's input for a key release: only Space's matters, the move it held ends.
pub(crate) fn released_input(sym: Keysym) -> Option<SelInput> {
    (sel_key(sym) == Some(SelKey::SpaceDown)).then(|| SelInput::Key(SelKey::SpaceUp, Mods::default()))
}

/// The model's input for a pointer event on the surface; None for events it has no use for.
/// A press of the right button is an Escape: the selector's gesture to cancel.
pub(crate) fn pointer_input(kind: &PointerEventKind, position: (f64, f64)) -> Option<SelInput> {
    let at = (position.0.floor() as i32, position.1.floor() as i32);
    match kind {
        PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Some(SelInput::Motion(at.0, at.1)),
        PointerEventKind::Press { button, .. } => match button::button(*button) {
            Some(Button::Left) => Some(SelInput::Press(at.0, at.1)),
            Some(Button::Right) => Some(SelInput::Key(SelKey::Escape, Mods::default())),
            _ => None,
        },
        PointerEventKind::Release { button, .. } if button::button(*button) == Some(Button::Left) => Some(SelInput::Release),
        _ => None,
    }
}

/// Runs `f`, catching a panic: logs `"capture error in <what>"` — never the panic's message — and
/// returns None.
pub(super) fn guarded<R>(what: &str, f: impl FnOnce() -> R) -> Option<R> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => Some(r),
        Err(_) => {
            log(&format!("capture error in {what}"));
            None
        }
    }
}

/// The output the captures work on: the focused one (by name among the bar's outputs), else the
/// first one the compositor listed; None with no output at all. The selector and the whole-screen
/// capture share this choice, so "the screen" is the one the selector would cover.
pub(crate) fn focused_output(compositor: &Feed<CompositorState>, outputs: &OutputState) -> Option<wl_output::WlOutput> {
    let wanted = match compositor {
        Feed::Ready(c) => c.focused_output().map(str::to_owned),
        _ => None,
    };
    let named = wanted.as_deref().and_then(|n| outputs.outputs().find(|o| outputs.info(o).and_then(|i| i.name).as_deref() == Some(n)));
    named.or_else(|| outputs.outputs().next())
}

impl App {
    /// Opens the selector on the focused output (by name among the bar's outputs; unknown → the
    /// compositor's choice). Another selector, the launcher, the pad and any popup go first (the host closes them).
    /// `capture`: the generation of the capture that asked for it, whose flow gets its answer; the
    /// debug verb's selector (None) answers nobody.
    pub(crate) fn select_open(&mut self, qh: &QueueHandle<App>, capture: Option<u64>) {
        // The same choice the whole-screen capture makes: the focused output, else the first one.
        let named = focused_output(&self.bar.compositor, &self.outputs);
        let info = named.as_ref().and_then(|o| self.outputs.info(o));
        let scale = info.as_ref().map_or(1, |i| i.scale_factor).max(1);
        let size = info.as_ref().and_then(|i| i.logical_size).map_or(FALLBACK_OUTPUT_SIZE, |(w, h)| (w.max(1) as u32, h.max(1) as u32));
        let bytes = (size.0 * scale as u32) as usize * (size.1 * scale as u32) as usize * 4;
        let Ok(pool) = SlotPool::new(pool_size(bytes, 0).max(4096), &self.shm) else {
            log("capture: no shared buffer, selector not opened");
            self.select_finished(None, SelectorAnswer::Failed, capture);
            return;
        };
        // The pool is made: a refusal closes nothing. The host closes what this must not share the screen with
        // (another selector, the launcher, the pad, any popup).
        if !self.ask_open_now(OpenAsk::Overlay(OverlayKind::Select)) {
            log("capture: selector not opened");
            self.select_finished(None, SelectorAnswer::Failed, capture);
            return;
        }
        let c = self.hover.cancel();
        self.hover_apply(c);
        let surface = self.compositor.create_surface(qh);
        let layer = self.layers.create_layer_surface(qh, surface, Layer::Overlay, Some(NAMESPACE), named.as_ref());
        // Anchored on the four edges with no size: the output's own. Exclusive zone -1: over the
        // bar, which a selection may include.
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_size(0, 0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        self.select.set(OpenSelect::new(layer, pool, named, (size, scale), capture));
        log("capture: selector opened");
    }

    /// `alpheus-launch --capture select`, the debug verb: opens the selector, or cancels it when it
    /// is already open. Nothing is captured: the selection is the surface's own.
    pub(crate) fn select_toggle(&mut self) {
        let qh = self.qh.clone();
        self.select_guarded("verb", |app| {
            if app.select.is_open() {
                app.select.close(SelectClose::Cancelled)
            } else {
                app.select_open(&qh, None);
                SelectOut::Nothing
            }
        });
    }

    /// Runs a selector entry point and maps what it answers; a panic closes the selector, the bar
    /// goes on.
    pub(crate) fn select_guarded(&mut self, what: &str, f: impl FnOnce(&mut App) -> SelectOut) {
        let out = match guarded(what, || f(self)) {
            Some(out) => out,
            None => guarded("close", || self.select.close(SelectClose::Error)).unwrap_or(SelectOut::Nothing),
        };
        self.map_select(out);
    }

    /// The selector's answer, said in fixed words, then handed to the capture flow with the
    /// generation of the capture that opened it. The debug verb's selector, even one a capture's
    /// replaces, answers nobody; an earlier capture's, left open by a reset, carries its own
    /// generation, so its close is never taken for the new capture's cancel.
    pub(crate) fn select_finished(&mut self, output: Option<wl_output::WlOutput>, answer: SelectorAnswer, capture: Option<u64>) {
        match answer {
            SelectorAnswer::Area(_) => log("capture: area selected"),
            SelectorAnswer::Cancelled | SelectorAnswer::Failed => log("capture: nothing selected"),
        }
        if let Some(generation) = capture {
            self.capture_selected(output, generation, answer);
        }
    }
}

/// The crosshair on the pointer entering a capture overlay (the selector's and the picker's).
pub(crate) fn crosshair(pointer: Option<&ThemedPointer>, conn: &Connection, kind: &PointerEventKind) {
    if matches!(kind, PointerEventKind::Enter { .. })
        && let Some(p) = pointer
    {
        let _ = p.set_cursor(conn, CursorIcon::Crosshair);
    }
}

#[cfg(test)]
mod tests;
