//! What the notification bubbles paint with, borrowed out of `App` for the length of one call.
//!
//! It is the fonts, the roles, the bar's row height and the compositor.
//!
//! Never: be kept in a field, or paint outside the buffer band it is handed (the caller's bounds
//! check), or panic.
//!
//! See: docs/features/notifications.md.

use crate::features::notify::BubbleSurface;
use crate::features::notify::bubbles::{self, BubbleBox};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::box_size;
use alpheus_surface::paint::grid_paint::GridPaint;
use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::LayerSurface;

/// What painting the bubbles reads of the rest of `App`: the fonts (their glyph caches change), the
/// roles, the bar's row height and the compositor (the input region). A borrow made at the call
/// (`BubbleCtx::split`), never kept.
pub(crate) struct BubbleCtx<'a> {
    fonts: &'a mut Fonts,
    roles: &'a Roles,
    compositor: &'a CompositorState,
    height: u32,
}

impl<'a> BubbleCtx<'a> {
    /// The bubbles and what they paint with, out of one `&mut App`: different fields, so both borrow.
    /// The one place that splits the borrow, as `Popups::split` is for the popups; the ratchet on
    /// free functions over `App` counts only functions at the left margin, so neither is a free one.
    pub(crate) fn split(app: &'a mut App) -> (&'a mut BubbleSurface, BubbleCtx<'a>) {
        let App { bubbles, fonts, roles, compositor, bar, .. } = app;
        (bubbles, BubbleCtx { fonts, roles, compositor, height: bar.config.height })
    }

    /// Each bubble's span and the surface's logical size at `scale`: every bubble as wide as the
    /// widest (they all hold `width` cells), the frame's room included (`popup::box_size`).
    pub(crate) fn layout(&mut self, stack: &[BubbleBox], scale: i32) -> (Vec<(u32, u32)>, (u32, u32)) {
        let e = scale.max(1);
        let row_height = self.height * e as u32;
        let advance = self.fonts.advance(e);
        let frame = self.fonts.frame(e);
        let sizes: Vec<(u32, u32)> = stack
            .iter()
            .map(|b| {
                let (columns, rows) = b.boxed.cells();
                box_size(columns, rows, advance, row_height, e, &frame)
            })
            .collect();
        let width = sizes.iter().map(|s| s.0).max().unwrap_or(0);
        let heights: Vec<u32> = sizes.iter().map(|s| s.1).collect();
        let spans = bubbles::spans(&heights, bubbles::GAP);
        let size = (width.max(1), bubbles::total_height(&spans).max(1));
        (spans, size)
    }

    /// One input rect per bubble, uncommitted (the caller's commit applies it): a click in a gap, or
    /// beside the bubbles, reaches what is under them.
    pub(crate) fn input_region(&self, layer: &LayerSurface, spans: &[(u32, u32)], width: u32) {
        match Region::new(self.compositor) {
            Ok(region) => {
                for (x, y, w, h) in bubbles::input_rects(spans, width) {
                    region.add(x, y, w, h);
                }
                // Copied by the request: the region may be destroyed (dropped) right after.
                layer.set_input_region(Some(region.wl_region()));
            }
            Err(e) => log(&format!("bubbles: input region: {word}", word = alpheus_base::log::error_word(&e))),
        }
    }

    /// `bubble` as a boxed surface of its own rows in `band` of the buffer (`width` px wide, `rows`
    /// tall at `scale`), the `urgent` frame when critical.
    pub(crate) fn paint(&mut self, bubble: &BubbleBox, band: &mut [u8], width: u32, rows: u32, scale: i32) {
        let ink = if bubble.critical { FrameInk::Urgent } else { FrameInk::Border };
        let row_height = self.height * scale as u32;
        self.fonts.paint_boxed(&bubble.boxed, self.roles, band, width, rows, row_height, scale, ink);
    }
}
