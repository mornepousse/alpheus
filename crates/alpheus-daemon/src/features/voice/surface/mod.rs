//! The pill's Wayland side: one small `Overlay` layer surface, bottom centre, above the OSD pill's
//! place so both can show. It is made when a view appears (a reading, a dictation, a note) and
//! dropped, with its own pool, when none is left, so nothing of it stays resident. Unlike the
//! OSD's pill it takes clicks: a left press on a button runs its verb through the path of
//! `alpheus-launch --read …` and `--dictate`. It takes no keyboard.
//!
//! `sync` is the one place that creates, redraws or drops the surface, from `VoiceApp::view`; the
//! voice feature calls it after each step. The rest are the hooks `wayland/layer.rs` and
//! `wayland/outputs.rs` route to, one per Wayland event.
//!
//! Never:
//! - draw a word of what is read or dictated (`pill/mod.rs`'s rows are states, counts and fixed notes);
//! - take the keyboard;
//! - log more than one line when the surface appears and one when it goes.
//!
//! See: docs/features/voice.md and docs/decisions.md ("The reading pill takes clicks").

use super::pill::{self, Button, PillView};
use crate::actions;
use crate::features::notify::{bubble_holds, bubble_start_scale};
use crate::grid::{Grid, Style};
use crate::list::{self, Boxed};
use crate::log::write as log;
use crate::painter::{FrameInk, GridPaint};
use crate::shell::popup::{box_size, cell_under_fitted};
use crate::wayland::{App, pick_buffer};
use alpheus_paint::overlay::{Redraw, plan_configure, plan_redraw};
use smithay_client_toolkit::reexports::client::Connection;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::seat::pointer::{CursorIcon, PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

/// The layer surface's namespace: what the compositor's rules (blur, for example) can match.
const NAMESPACE: &str = "alpheus-voice";

/// What a view looks like: the one row, its buttons and where the first one sits.
struct Layout {
    boxed: Boxed,
    buttons: Vec<Button>,
    /// The first button's cell in `boxed`'s own columns (the padding included), for `pill::hit`.
    first_button: usize,
}

/// The row of `view`: its line, two blank cells, then its buttons a cell apart.
fn layout(view: &PillView) -> Layout {
    let (line, buttons) = pill::rows(view);
    let line_cells = line.chars().count() as u16;
    let n = buttons.len() as u16;
    let first = if n == 0 { line_cells } else { line_cells + 2 };
    let width = (first + (2 * n).saturating_sub(1)).max(1);
    let mut g = Grid::empty(width);
    g.write(0, width, &line, Style::NORMAL);
    for (i, b) in buttons.iter().enumerate() {
        g.write(first + 2 * i as u16, width, &b.glyph().to_string(), Style::ACCENT);
    }
    // `list::padded` puts one blank cell before the row.
    Layout { boxed: list::padded(&[g]), buttons, first_button: usize::from(first) + 1 }
}

/// Everything the shown pill holds; dropped whole when it goes.
pub(crate) struct OpenPill {
    layer: LayerSurface,
    /// Its own pool: dropped with the pill (a SlotPool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// The row wanted, its buttons, and the logical size asked or imposed.
    layout: Layout,
    size: (u32, u32),
    output: Option<wl_output::WlOutput>,
    scale: i32,
    configured: bool,
    /// The row last committed: an unchanged one is not repainted.
    last: Option<Boxed>,
}

/// The surface follows the view: none when there is none; created, resized or left as it is.
pub(crate) fn sync(app: &mut App) {
    let Some(view) = app.voice.view() else {
        app.voice.refusal_forgotten();
        return drop_pill(app);
    };
    let layout = layout(&view);
    match app.voice.pill.as_ref() {
        Some(open) if open.layout.boxed == layout.boxed && open.layout.buttons == layout.buttons => {}
        Some(_) => update(app, layout),
        None => create(app, layout),
    }
}

/// The pill's logical size at `scale`: its cells plus the frame's room.
fn size_at(app: &mut App, boxed: &Boxed, scale: i32) -> (u32, u32) {
    let e = scale.max(1);
    let (columns, rows) = boxed.cells();
    let row_height = app.bar.config.height * e as u32;
    let advance = app.fonts.advance(e);
    let frame = app.fonts.frame(e);
    let (w, h) = box_size(columns, rows, advance, row_height, e, &frame);
    (w.max(1), h.max(1))
}

fn create(app: &mut App, layout: Layout) {
    let (output, _) = crate::features::notify::focused_output(&app.bar.compositor, &app.outputs);
    let scale = bubble_start_scale(output.as_ref().and_then(|o| app.outputs.info(o)).map(|i| i.scale_factor));
    let size = size_at(app, &layout.boxed, scale);
    let k = scale as usize;
    let bytes = (size.0 as usize * k) * (size.1 as usize * k) * 4;
    let Ok(pool) = SlotPool::new((2 * bytes).max(4096), &app.shm) else {
        if app.voice.refusal_to_log() {
            log("voice: pill: no shared buffer, not shown");
        }
        return;
    };
    // Raised above the OSD pill's place, so both can show.
    let osd_height = crate::features::osd::surface::pill_height(app, scale);
    let margin = pill::margin(app.bar.config.osd.margin, osd_height);
    let surface = app.compositor.create_surface(&app.qh);
    let layer = app.layers.create_layer_surface(&app.qh, surface, Layer::Overlay, Some(NAMESPACE), output.as_ref());
    layer.set_anchor(Anchor::BOTTOM);
    layer.set_margin(0, 0, i32::try_from(margin).unwrap_or(0), 0);
    layer.set_exclusive_zone(0);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(size.0, size.1);
    // No input region set: the whole surface, which is the pill's box and nothing else.
    layer.commit();
    log("voice: pill shown");
    app.voice.pill = Some(OpenPill { layer, pool, buffers: Vec::new(), layout, size, output, scale, configured: false, last: None });
}

/// The row changed: a new size is asked (its configure draws), or the same one is drawn.
fn update(app: &mut App, layout: Layout) {
    let Some(scale) = app.voice.pill.as_ref().map(|o| o.scale) else { return };
    let wanted = size_at(app, &layout.boxed, scale);
    let Some(open) = app.voice.pill.as_mut() else { return };
    open.layout = layout;
    resize(open, wanted);
    draw(app);
}

fn resize(open: &mut OpenPill, wanted: (u32, u32)) {
    match plan_redraw(open.size, wanted, open.configured) {
        Redraw::Resize(w, h) => {
            open.size = (w, h);
            open.layer.set_size(w, h);
            open.layer.commit();
            open.last = None;
        }
        Redraw::Draw => {}
        Redraw::Wait => open.layer.commit(),
    }
}

/// Paints the row as a boxed surface; an unchanged row commits nothing.
fn draw(app: &mut App) {
    let height = app.bar.config.height;
    let App { voice, fonts, roles, .. } = app;
    let Some(open) = voice.pill.as_mut() else { return };
    if !open.configured || open.last.as_ref() == Some(&open.layout.boxed) {
        return;
    }
    let e = open.scale.max(1);
    let ue = e as u32;
    let (w, h) = (open.size.0 * ue, open.size.1 * ue);
    let OpenPill { buffers, pool, layer, layout, .. } = open;
    let Some(used) = pick_buffer(buffers, pool, w, h) else { return };
    let Some(px) = buffers[used].0.canvas(pool) else {
        if voice.refusal_to_log() {
            log("voice: pill buffer busy");
        }
        return;
    };
    px.fill(0);
    fonts.paint_boxed(&layout.boxed, roles, px, w, h, height * ue, e, FrameInk::Border);
    let surface = layer.wl_surface();
    surface.set_buffer_scale(e);
    surface.damage_buffer(0, 0, w as i32, h as i32);
    if buffers[used].0.attach_to(surface).is_err() {
        return;
    }
    layer.commit();
    open.last = Some(open.layout.boxed.clone());
}

/// Drops the surface, if there is one: its buffers and pool go with it.
fn drop_pill(app: &mut App) {
    let Some(open) = app.voice.pill.take() else { return };
    drop(open);
    log("voice: pill gone");
    crate::memory::release_memory();
}

/// Whether `surface` is the pill's (checked by identity).
pub(crate) fn owns(app: &App, surface: &wl_surface::WlSurface) -> bool {
    app.voice.pill.as_ref().is_some_and(|open| open.layer.wl_surface() == surface)
}

/// The pill's configure (the caller checked `owns`): an imposed size is obeyed, then drawn.
pub(crate) fn configured(app: &mut App, size: (u32, u32)) {
    let Some(open) = app.voice.pill.as_mut() else { return };
    if let Some(imposed) = plan_configure(open.size, size) {
        open.size = imposed;
    }
    open.configured = true;
    open.last = None;
    draw(app);
}

/// The compositor closed the pill: dropped, never reopened by itself; the next change shows a new one.
pub(crate) fn closed(app: &mut App) {
    drop_pill(app);
}

/// A scale change of the pill's surface: sized and drawn again.
pub(crate) fn scale(app: &mut App, factor: i32) {
    let Some((boxed, scale)) = app.voice.pill.as_ref().map(|o| (o.layout.boxed.clone(), o.scale)) else { return };
    if scale == factor {
        return;
    }
    let size = size_at(app, &boxed, factor);
    if let Some(open) = app.voice.pill.as_mut() {
        open.scale = factor;
        open.last = None;
        resize(open, size);
    }
    draw(app);
}

/// An output went away: the pill on it is dropped (it is transient: never moved).
pub(crate) fn output_gone(app: &mut App, output: &wl_output::WlOutput) {
    if app.voice.pill.as_ref().is_some_and(|open| bubble_holds(open.output.as_ref(), output)) {
        drop_pill(app);
    }
}

/// The button under a press at `position` (logical px).
fn button_at(app: &mut App, position: (f64, f64)) -> Option<Button> {
    let height = app.bar.config.height;
    let (scale, size) = app.voice.pill.as_ref().map(|o| (o.scale.max(1), o.size))?;
    let (advance, frame) = (app.fonts.advance(scale), app.fonts.frame(scale));
    let open = app.voice.pill.as_ref()?;
    let cells = open.layout.boxed.cells();
    let (column, _) = cell_under_fitted(position.0, position.1, scale, advance, height * scale as u32, &frame, cells, size)?;
    pill::hit(&open.layout.buttons, usize::from(column), open.layout.first_button)
}

/// Pointer events on the pill; false: not ours. A left press on a button runs its verb as the key does.
pub(crate) fn pointer(app: &mut App, conn: &Connection, ev: &PointerEvent) -> bool {
    if !owns(app, &ev.surface) {
        return false;
    }
    match &ev.kind {
        PointerEventKind::Enter { .. } => {
            if let Some(p) = &app.pointer {
                let _ = p.set_cursor(conn, CursorIcon::Default);
            }
        }
        PointerEventKind::Press { button, .. } if matches!(actions::button(*button), Some(actions::Button::Left)) => {
            let view = app.voice.view();
            if let Some(request) = view.zip(button_at(app, ev.position)).and_then(|(v, b)| pill::verb_of(&v, b)) {
                super::app::request(app, &request);
            }
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests;
