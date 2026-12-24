//! `Scrim`, a 1×1 surface stretched over one output: it catches a click outside the box, or dims.

use crate::overlay::scrim_fill::{ScrimFill, scrim_exclusive_zone, scrim_pixel};
use smithay_client_toolkit::compositor::{CompositorState, SurfaceData};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Dispatch, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::reexports::protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface, LayerSurfaceData};
use smithay_client_toolkit::shm::slot::{Buffer, CreateBufferError, SlotPool};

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
