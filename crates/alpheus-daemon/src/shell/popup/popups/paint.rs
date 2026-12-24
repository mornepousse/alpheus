//! Painting the open popup: its rows into a buffer of its own, and the reposition that comes first
//! when their size changed.
//!
//! See: docs/features/bar.md.

use super::*;
use crate::wayland::buffers::pick_buffer;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::fonts::Fonts;

/// What painting a popup reads of the rest of `App`: the fonts (their glyph caches change), the
/// roles, the bar's row height and its band offset (`placement::band_offset`). A borrow made at the
/// call (`Popups::split`), never kept. It names a paint type, so it is the popup host's and not
/// the vocabulary's, which names no paint crate.
pub(crate) struct PaintCtx<'a> {
    fonts: &'a mut Fonts,
    roles: &'a Roles,
    height: u32,
    band: (u32, u32),
}

impl<'a> PaintCtx<'a> {
    pub(crate) fn new(fonts: &'a mut Fonts, roles: &'a Roles, height: u32, band: (u32, u32)) -> Self {
        PaintCtx { fonts, roles, height, band }
    }
}

impl Popups {
    /// The host and what it paints with, out of one `&mut App`: different fields, so both borrow.
    pub(crate) fn split(app: &mut App) -> (&mut Popups, PaintCtx<'_>) {
        let App { popup, fonts, roles, bar, .. } = app;
        (popup, PaintCtx::new(fonts, roles, bar.config.height, alpheus_bar::layout::placement::band_offset(bar.style)))
    }

    /// Paints `rows` (resizing when their size changed: reposition when xdg_wm_base ≥ 3, else a new
    /// buffer size).
    pub(crate) fn paint(&mut self, rows: Boxed, ctx: &mut PaintCtx) {
        let Some(open) = self.open.as_mut() else { return };
        let cells = rows.cells();
        open.rows = rows;
        if cells != open.cells && self.reposition(cells, ctx) {
            return; // its configure paints
        }
        self.draw(ctx);
    }

    /// The open popup redrawn even if its rows did not change (a new theme).
    pub(crate) fn repaint(&mut self, ctx: &mut PaintCtx) {
        if let Some(open) = self.open.as_mut() {
            open.last = None;
        }
        self.draw(ctx);
    }

    /// Scale change of the popup: repainted at the new scale; false: `surface` is not its own.
    pub(crate) fn rescale(&mut self, surface: &wl_surface::WlSurface, factor: i32, ctx: &mut PaintCtx) -> bool {
        let Some(open) = self.open.as_mut().filter(|o| o.wl_surface() == surface) else { return false };
        if open.scale != factor {
            open.scale = factor;
            open.last = None;
            let cells = open.cells;
            // Through `paint`'s own resize path: the placement must be recomputed at the new scale,
            // not just redrawn at the old one.
            if !self.reposition(cells, ctx) {
                self.draw(ctx);
            }
        }
        true
    }

    /// The compositor sized `popup` (resize-y may have shortened it; never zero): drawn now.
    pub(crate) fn configured(&mut self, popup: &Popup, size: (i32, i32), ctx: &mut PaintCtx) {
        let Some(open) = self.open.as_mut().filter(|o| o.popup == *popup) else { return };
        open.size = (size.0.max(1) as u32, size.1.max(1) as u32);
        open.configured = true;
        open.last = None;
        self.draw(ctx);
    }

    /// The cell under `position` of `surface`'s popup: None when `surface` is not its own; Some(None)
    /// in the frame's margin.
    pub(crate) fn cell_at(&self, surface: &wl_surface::WlSurface, position: (f64, f64), ctx: &mut PaintCtx) -> Option<Option<(u16, u16)>> {
        let open = self.open.as_ref().filter(|o| o.wl_surface() == surface)?;
        let e = open.scale.max(1);
        let frame = ctx.fonts.frame(e);
        Some(cell_under_fitted(position.0, position.1, e, ctx.fonts.advance(e), ctx.height * e as u32, &frame, open.cells, open.size))
    }

    /// Recomputes the positioner's size and anchor rect for `cells` at the popup's current scale, and
    /// asks the compositor to reposition it (xdg_wm_base ≥ 3) or just updates `size` for the next
    /// buffer (older compositors); true: a reposition was requested, its `configure` paints, so the
    /// caller must not draw now. The SAME cell count can still occupy a slightly different pixel size
    /// at a different scale (the font's physical advance does not always scale exactly), so a scale
    /// change recomputes the placement too, not just redraws in place.
    fn reposition(&mut self, cells: (u16, u16), ctx: &mut PaintCtx) -> bool {
        let reposition = self.xdg.as_ref().is_some_and(|x| x.xdg_wm_base().version() >= REPOSITION_VERSION);
        let Popups { open, xdg, .. } = self;
        let Some(open) = open.as_mut() else { return false };
        open.cells = cells;
        let e = open.scale.max(1);
        let advance = ctx.fonts.advance(e);
        let size = box_size(cells.0, cells.1, advance, ctx.height * e as u32, e, &ctx.fonts.frame(e));
        let p = placement(&open.anchor, size, logical_advance(advance, e), ctx.height).inside(ctx.band);
        open.size = (p.width as u32, p.height as u32);
        if let (true, Some(xdg)) = (reposition, xdg.as_ref())
            && let Ok(positioner) = XdgPositioner::new(xdg)
        {
            positioner.set_size(p.width, p.height);
            positioner.set_anchor_rect(p.anchor_x, 0, p.anchor_width, p.bar_height);
            positioner.set_anchor(Edge::BottomLeft);
            positioner.set_gravity(Gravity::BottomRight);
            positioner
                .set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::FlipY | ConstraintAdjustment::ResizeY);
            open.token += 1;
            open.popup.reposition(&positioner, open.token);
            open.configured = false; // its configure paints
            return true;
        }
        // xdg_wm_base < 3, or the positioner failed: a buffer of the new size, drawn now.
        false
    }

    fn draw(&mut self, ctx: &mut PaintCtx) {
        let Some(open) = self.open.as_mut() else { return };
        if !open.configured || open.last.as_ref() == Some(&open.rows) {
            return;
        }
        let e = open.scale.max(1);
        let (w, h) = (open.size.0 * e as u32, open.size.1 * e as u32);
        let OpenPopup { buffers, pool, popup, rows, .. } = open;
        let Some(used) = pick_buffer(buffers, pool, w, h) else { return };
        let Some(px) = buffers[used].0.canvas(pool) else { return };
        px.fill(0);
        ctx.fonts.paint_boxed(rows, ctx.roles, px, w, h, ctx.height * e as u32, e, FrameInk::Border);
        let surface = popup.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        surface.commit();
        open.last = Some(open.rows.clone());
    }
}
