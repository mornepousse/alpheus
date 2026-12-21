//! The pieces every overlay surface (the launcher's box, the notepad's, the control center's) is made of:
//! the output's cell grid, the redraw and configure decisions, the pool's size, the box's size and
//! hit test in cells, and the scrim: transparent to catch a click outside, or dimming the output.
//!
//! All pure but `Scrim`, which owns a layer surface and a viewport; what drives them (the
//! surface's own state, the event loop) stays in each program.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use crate::frame::Frame;
use smithay_client_toolkit::compositor::{CompositorState, SurfaceData};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Dispatch, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::reexports::protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardData, KeyboardError, KeyboardHandler};
use smithay_client_toolkit::seat::{Capability, SeatError, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface, LayerSurfaceData};
use smithay_client_toolkit::shm::slot::{Buffer, CreateBufferError, SlotPool};

/// Logical size assumed when no output announced one (never seen on a real
/// compositor; keeps the box sane rather than zero-sized).
pub const FALLBACK_OUTPUT_SIZE: (u32, u32) = (1280, 720);

/// Number of cells in a physical width.
pub fn columns(width_phys: u32, advance: f32) -> u16 {
    if advance <= 0.0 {
        return 0;
    }
    ((width_phys as f32 / advance).floor() as u32).min(u32::from(u16::MAX)) as u16
}

/// Output grid in cells (for view::layout) from its logical size.
pub fn output_cells(width: u32, height: u32, advance_phys: f32, row_height: u32, scale: i32) -> (u16, u16) {
    let e = scale.max(1) as u32;
    let columns = columns(width * e, advance_phys);
    let rows = (height * e).checked_div(row_height).map_or(0, |r| r.min(u32::from(u16::MAX)) as u16);
    (columns, rows)
}

/// What a redraw does with the box (pure decision).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redraw {
    /// New logical size: set_size + commit; the compositor's configure redraws.
    Resize(u32, u32),
    Draw,
    /// Not configured yet: the first configure draws.
    Wait,
}

pub fn plan_redraw(current: (u32, u32), wanted: (u32, u32), configured: bool) -> Redraw {
    if current != wanted {
        Redraw::Resize(wanted.0, wanted.1)
    } else if configured {
        Redraw::Draw
    } else {
        Redraw::Wait
    }
}

/// The size a configure imposes, when it is not the one asked: a 0
/// dimension is "the client's choice", i.e. what was asked.
pub fn plan_configure(asked: (u32, u32), configured: (u32, u32)) -> Option<(u32, u32)> {
    let w = if configured.0 == 0 { asked.0 } else { configured.0 };
    let h = if configured.1 == 0 { asked.1 } else { configured.1 };
    ((w, h) != asked).then_some((w, h))
}

/// Bytes the box's shared-memory pool must carry: two buffers of its own
/// frame (`pick_buffer` alternates between them so a redraw never waits on
/// the compositor still holding the previous one), plus a small, fixed
/// share per output for that output's scrim — a 1×1 buffer, a handful of
/// real bytes, rounded up generously for wl_shm's own per-slot bookkeeping.
/// The box and every scrim share this one pool (`Scrim::show`'s `pool`
/// argument is `OpenLauncher::pool`, the same value): sizing it for the box
/// alone left a scrim with nowhere to allocate its buffer on a multi-output
/// session.
///
/// SlotPool rounds each slot up to 64 bytes: each frame is counted rounded, or the second buffer
/// would miss by a few bytes and the pool would double at the first redraw.
pub fn pool_size(frame_bytes: usize, outputs: usize) -> usize {
    2 * frame_bytes.next_multiple_of(64) + 64 * outputs
}

/// Whether a newly announced output should get a scrim of its own: only
/// while the launcher is open (closed: nothing to catch a click outside
/// of) AND only with `wp_viewporter` (`make_scrim`'s own early return
/// already covers it, this is the decision pulled out in front of it).
/// Pulled out so it is tested without
/// a real output or viewporter.
pub fn adds_scrim(open: bool, has_viewporter: bool) -> bool {
    open && has_viewporter
}

/// Which wlr-layer-shell layer a scrim uses: `Layer::Overlay`, the SAME
/// layer as the box — not `Layer::Top`, which Hyprland draws BENEATH a
/// fullscreen window (a fullscreen game on Hyprland, for example). A scrim on Top would then never see a click at all, silently
/// breaking "click outside" the moment a game is focused.
/// Pulled out as its own function so the choice is a
/// tested value, not just a literal buried in `make_scrim`.
pub fn scrim_layer() -> Layer {
    Layer::Overlay
}

/// What runs for each repeated key: SCTK's own `RepeatCallback`, which it does not export.
pub type Repeat<D> = Box<dyn FnMut(&mut D, &wl_keyboard::WlKeyboard, KeyEvent) + 'static>;

/// The keyboard of `seat`, with SCTK's key repeat on `handle`'s loop (`repeat` runs for each repeated
/// key). The one place the binding call is made: the bar's popups and the launcher, and the control
/// center's surface, share it.
pub fn keyboard_with_repeat<D>(
    seats: &mut SeatState,
    qh: &QueueHandle<D>,
    seat: &wl_seat::WlSeat,
    handle: LoopHandle<'static, D>,
    repeat: Repeat<D>,
) -> Result<wl_keyboard::WlKeyboard, KeyboardError>
where
    D: Dispatch<wl_keyboard::WlKeyboard, KeyboardData<D, ()>> + KeyboardHandler + 'static,
{
    let has_keyboard = seats.info(seat).map(|info| info.has_keyboard);
    bind_if_keyboard(has_keyboard, || seats.get_keyboard_with_repeat(qh, seat, None, handle, repeat))
}

/// SCTK builds the keyboard's data (and parses the Compose table of the locale, about 1.5 ms per
/// open) before it looks at the seat's capabilities: a seat known to have no keyboard is refused
/// here, `bind` never called. What a regression costs and how it is guarded:
/// `docs/measurements.md`, "the `overlay.rs` seat pre-check".
fn bind_if_keyboard<T>(has_keyboard: Option<bool>, bind: impl FnOnce() -> Result<T, KeyboardError>) -> Result<T, KeyboardError> {
    if has_keyboard == Some(false) {
        return Err(SeatError::UnsupportedCapability(Capability::Keyboard).into());
    }
    bind()
}

/// What a scrim is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrimFill {
    /// Fully transparent, beside the bar: only catches a click outside the box.
    Clear,
    /// Black at 40 %, over the bar: the prompt that must have the whole screen's attention.
    Dim,
}

/// The dim: black at 40 %, premultiplied BGRA (owner's choice, 2026-12-03).
pub const DIM_PIXEL: [u8; 4] = [0, 0, 0, 102];

/// The scrim's one pixel.
pub fn scrim_pixel(fill: ScrimFill) -> [u8; 4] {
    match fill {
        ScrimFill::Clear => [0; 4],
        ScrimFill::Dim => DIM_PIXEL,
    }
}

/// The scrim's exclusive zone: 0 places a clear one beside the bar, -1 stretches a dim one over it.
pub fn scrim_exclusive_zone(fill: ScrimFill) -> i32 {
    match fill {
        ScrimFill::Clear => 0,
        ScrimFill::Dim => -1,
    }
}

/// A 1×1 surface covering one output, transparent (outside the bar's exclusive zone: a press on it
/// is a click outside the box) or dimming (over the bar).
pub struct Scrim {
    pub output: wl_output::WlOutput,
    pub layer: LayerSurface,
    pub viewport: WpViewport,
    pub buffer: Option<Buffer>,
    pub fill: ScrimFill,
}

impl Scrim {
    /// One output's transparent scrim under `namespace`: a layer surface over the whole output (beside
    /// the bar's exclusive zone, never over it) taking no keyboard, a viewport to scale its 1×1 buffer
    /// to the output. None without `wp_viewporter`.
    pub fn new<D>(
        compositor: &CompositorState,
        layers: &LayerShell,
        viewporter: Option<&WpViewporter>,
        output: wl_output::WlOutput,
        qh: &QueueHandle<D>,
        namespace: &'static str,
    ) -> Option<Scrim>
    where
        D: Dispatch<wl_surface::WlSurface, SurfaceData<()>>
            + Dispatch<WpViewport, ()>
            + Dispatch<ZwlrLayerSurfaceV1, LayerSurfaceData>
            + 'static,
    {
        Self::with(compositor, layers, viewporter, output, qh, namespace, ScrimFill::Clear)
    }

    /// `new` with the fill chosen: `Dim` covers the bar too.
    pub fn with<D>(
        compositor: &CompositorState,
        layers: &LayerShell,
        viewporter: Option<&WpViewporter>,
        output: wl_output::WlOutput,
        qh: &QueueHandle<D>,
        namespace: &'static str,
        fill: ScrimFill,
    ) -> Option<Scrim>
    where
        D: Dispatch<wl_surface::WlSurface, SurfaceData<()>>
            + Dispatch<WpViewport, ()>
            + Dispatch<ZwlrLayerSurfaceV1, LayerSurfaceData>
            + 'static,
    {
        let viewporter = viewporter?;
        let surface = compositor.create_surface(qh);
        let layer = layers.create_layer_surface(qh, surface, scrim_layer(), Some(namespace), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(scrim_exclusive_zone(fill));
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        let viewport = viewporter.get_viewport(layer.wl_surface(), qh, ());
        layer.commit();
        Some(Scrim { output, layer, viewport, buffer: None, fill })
    }

    /// Attaches the 1×1 buffer of the scrim's fill (once) and scales it to `size`; the buffer's failure is the
    /// caller's to log.
    pub fn show(&mut self, pool: &mut SlotPool, (w, h): (u32, u32)) -> Result<(), CreateBufferError> {
        if self.buffer.is_none() {
            let (buffer, canvas) = pool.create_buffer(1, 1, 4, wl_shm::Format::Argb8888)?;
            canvas[..4].copy_from_slice(&scrim_pixel(self.fill));
            self.buffer = Some(buffer);
        }
        self.viewport.set_destination(w.max(1) as i32, h.max(1) as i32);
        let surface = self.layer.wl_surface();
        if let Some(b) = &self.buffer {
            // On a reconfigure the compositor still holds it: attach fails
            // and only the destination changes, which is all that's needed.
            let _ = b.attach_to(surface);
        }
        surface.damage_buffer(0, 0, 1, 1);
        self.layer.commit();
        Ok(())
    }
}

impl Drop for Scrim {
    fn drop(&mut self) {
        // The viewport before its surface (the layer surface goes with the field).
        self.viewport.destroy();
    }
}

/// Logical px size of a box of cells and its frame: the width rounded UP (never cut the last
/// column), whole rows of `row_height` physical px.
pub fn box_size(columns: u16, rows: u16, advance_phys: f32, row_height: u32, scale: i32, frame: &Frame) -> (u32, u32) {
    let e = scale.max(1) as u32;
    let (extra_w, extra_h) = frame.extra();
    let width_phys = (f32::from(columns) * advance_phys).ceil() as u32 + extra_w;
    (width_phys.div_ceil(e), (u32::from(rows) * row_height + extra_h).div_ceil(e))
}

/// Pointer position (logical px) → the (column, row) of the `cells` box's cells under it; None in
/// the frame's margin (and past the last cell), where no cell is.
pub fn cell_under(x: f64, y: f64, scale: i32, advance_phys: f32, row_height: u32, frame: &Frame, cells: (u16, u16)) -> Option<(u16, u16)> {
    let e = f64::from(scale.max(1));
    let (px, py) = (x * e - f64::from(frame.side), y * e - f64::from(frame.top));
    if px < 0.0 || py < 0.0 || advance_phys <= 0.0 || row_height == 0 {
        return None;
    }
    let column = (px / f64::from(advance_phys)).floor();
    let row = (py / f64::from(row_height)).floor();
    (column < f64::from(cells.0) && row < f64::from(cells.1)).then_some((column as u16, row as u16))
}

/// `cell_under` on the frame as it is PAINTED: `paint_boxed` refits `frame` inside the surface
/// (`size`, logical px) so the room the cells leave over is shared evenly between the sides, and the
/// pointer must be resolved against that same refitted frame, never the raw one (the two drift at
/// scale 3, where the logical rounding leaves px over). The popups and the launcher box both hit-test
/// through here. (`cell_and_eighth_under_fitted` also tells where in its row the pointer is.)
#[allow(clippy::too_many_arguments)]
pub fn cell_under_fitted(
    x: f64,
    y: f64,
    scale: i32,
    advance_phys: f32,
    row_height: u32,
    frame: &Frame,
    cells: (u16, u16),
    size: (u32, u32),
) -> Option<(u16, u16)> {
    let e = scale.max(1) as u32;
    let frame = frame.fitted(cells, advance_phys, row_height, (size.0 * e, size.1 * e));
    cell_under(x, y, scale, advance_phys, row_height, &frame, cells)
}

/// One row is this many eighths: the unit of the vertical nudge of a row (`list::Boxed`).
pub const EIGHTHS: i32 = 8;

/// `cell_under_fitted`, and the eighth (`0..EIGHTHS`) of the cell's row the pointer is on: the
/// largest `k` such that a row nudged `k` eighths starts at or above the pointer's physical pixel
/// row, the painter's own rounding (`floor(k * row_height / 8)`), so a click lands on the row drawn
/// under it.
#[allow(clippy::too_many_arguments)]
pub fn cell_and_eighth_under_fitted(
    x: f64,
    y: f64,
    scale: i32,
    advance_phys: f32,
    row_height: u32,
    frame: &Frame,
    cells: (u16, u16),
    size: (u32, u32),
) -> Option<(u16, u16, u8)> {
    let e = scale.max(1) as u32;
    let frame = frame.fitted(cells, advance_phys, row_height, (size.0 * e, size.1 * e));
    let (column, row) = cell_under(x, y, scale, advance_phys, row_height, &frame, cells)?;
    let depth = (y * f64::from(e) - f64::from(frame.top)).floor() as u32 - u32::from(row) * row_height;
    let eighth = ((EIGHTHS as u32 * (depth + 1)).div_ceil(row_height) - 1).min(EIGHTHS as u32 - 1);
    Some((column, row, eighth as u8))
}

#[cfg(test)]
mod tests;
