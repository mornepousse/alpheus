//! One bar's surface on its output, and what happens to it: placed, configured, drawn, closed, restored.

use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::placement::Placement;
use alpheus_bar::paint::bar_frame::BarFrame;
use alpheus_bar::paint::rect::Rect;
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::reexports::client::protocol::wl_output;
use smithay_client_toolkit::shell::wlr_layer::LayerSurface;
use smithay_client_toolkit::shm::slot::Buffer;

pub(crate) struct Surface {
    output: wl_output::WlOutput,
    pub(crate) name: String,
    pub(crate) layer: LayerSurface,
    /// Logical width given by the compositor (0 before the first configure).
    pub(crate) width: u32,
    pub(crate) scale: i32,
    pub(crate) configured: bool,
    /// Where this bar's layer surface is placed (margin, size, exclusive zone, input region): the
    /// style's `Placement` it was last given.
    pub(crate) placement: Placement,
    /// A new placement was asked and its configure has not come yet: nothing is painted meanwhile,
    /// since a buffer of the old size would not match.
    pub(crate) placing: bool,
    /// The surface height of the placement before the latest one: a configure of that height
    /// answers an earlier request, and keeps the hold (`still_placing`).
    placed_from: u32,
    /// Configures received since the latest placement (saturating): only the first can keep the
    /// hold (`still_placing`).
    answered: u8,
    /// Last grid drawn: no redraw if nothing changed.
    pub(crate) last: Option<Grid>,
    /// SHM buffers reused across redraws, each with the physical size it
    /// was created at — `plan_buffer` needs it to decide whether a buffer
    /// still fits. At most two in steady state: the compositor keeps the
    /// currently displayed one locked until a newer one is committed (see
    /// `BufferPlan`'s doc), so one persisted buffer is never enough to
    /// avoid reallocating on every redraw. Empty before the first draw,
    /// after a resize whose old buffers no longer match, or once
    /// invalidated by a pool recreation (`shrink_pool_if_needed`: a buffer
    /// only belongs to the pool that created it).
    pub(crate) buffers: Vec<(Buffer, u32, u32)>,
    /// The pixels last painted, so that a frame draws only the columns that changed. Forgotten
    /// whenever `last` is None.
    frame: BarFrame,
    /// The opaque region last sent (logical px, `paint::opaque_rects`): sent again only when it
    /// changes. Empty before the first draw.
    opaque: Vec<Rect>,
    /// The last attempt to send the opaque region failed: retried on every frame, logged once (`first_failure`).
    opaque_failing: bool,
}

impl Surface {
    /// The logical height of the output this bar is on, 720 when it reports no size.
    pub(crate) fn output_height(&self, outputs: &OutputState) -> u32 {
        outputs.info(&self.output).and_then(|o| o.logical_size).map_or(720, |(_, h)| h.max(1) as u32)
    }
}

pub(in crate::wayland) mod damage;
mod layer;
mod outputs;
pub(crate) mod placing;
pub(crate) mod restore;
pub(crate) mod surfaces;
#[cfg(test)]
mod tests;
