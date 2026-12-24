//! A backdrop: the background layer surface of one output, showing the colour or a frame.
//!
//! Never: take the keyboard or the pointer; keep a pool or a buffer after its commit; log a size, a
//! name or a path.
//! See: docs/features/wallpaper.md ("How it is built")

use super::decode::size::Size;
use crate::wayland::App;
use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::globals::ProvidesBoundGlobal;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::backend::protocol::Message;
use smithay_client_toolkit::reexports::client::backend::{Backend, ObjectData, ObjectId};
use smithay_client_toolkit::reexports::client::protocol::{wl_buffer::WlBuffer, wl_output::WlOutput, wl_shm};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface};
use smithay_client_toolkit::shm::{Shm, raw::RawPool};
use std::os::fd::OwnedFd;
use std::sync::Arc;

/// The namespace of the wallpaper's layer surfaces.
const NAMESPACE: &str = "alpheus-wallpaper";

/// One output's backdrop.
pub(crate) struct Backdrop {
    pub output: WlOutput,
    pub layer: LayerSurface,
    /// Scales the buffer to the logical size; None without `wp_viewporter`.
    viewport: Option<WpViewport>,
    /// The logical size the compositor configured; None before the first configure.
    pub logical: Option<Size>,
    pub scale: i32,
    /// The buffer size and the name of the frame on screen; None while it shows the colour.
    pub shown: Option<(Size, Box<str>)>,
}

/// A buffer nobody listens to: `wl_buffer.release` is of no use to a pool dropped at once.
struct Unwatched;

/// One frame's pool and buffer, shared by every backdrop of its size and dropped as soon as the
/// last one has committed it (swaybg's order): nothing of the image stays resident. Made on the
/// decode thread, which draws into the pool's own pages: the loop thread only attaches it.
pub struct Frame {
    // Dropped after `buffer` is destroyed (below), never before.
    _pool: RawPool,
    buffer: WlBuffer,
    size: Size,
}

/// The buffer size of a surface of `logical` size at an integer `scale` (never below 1).
pub(crate) fn buffer_size((w, h): Size, scale: i32) -> Size {
    let s = scale.max(1) as u32;
    (w.saturating_mul(s), h.saturating_mul(s))
}

impl ObjectData for Unwatched {
    fn event(self: Arc<Self>, _: &Backend, _: Message<ObjectId, OwnedFd>) -> Option<Arc<dyn ObjectData>> {
        None
    }
    fn destroyed(&self, _: ObjectId) {}
}

impl Backdrop {
    /// The surface for `output`, created uncommitted-content: its first commit asks the compositor
    /// for a size, and nothing is painted before the configure.
    pub(super) fn new(
        compositor: &CompositorState,
        layers: &LayerShell,
        viewporter: Option<&WpViewporter>,
        output: &WlOutput,
        scale: i32,
        qh: &QueueHandle<App>,
    ) -> Backdrop {
        let surface = compositor.create_surface(qh);
        let layer = layers.create_layer_surface(qh, surface, Layer::Background, Some(NAMESPACE), Some(output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        // -1: under the bars, never moved by their exclusive zone.
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        // Empty: copied by the request, so the region may be dropped right after.
        if let Ok(region) = Region::new(compositor) {
            layer.set_input_region(Some(region.wl_region()));
        }
        let viewport = viewporter.map(|v| v.get_viewport(layer.wl_surface(), qh, ()));
        layer.commit();
        Backdrop { output: output.clone(), layer, viewport, logical: None, scale: scale.max(1), shown: None }
    }

    /// The buffer size, once configured: the logical size times the scale.
    pub(super) fn buffer_size(&self) -> Option<Size> {
        self.logical.map(|l| buffer_size(l, self.scale))
    }

    /// The colour over the whole surface (`0xrrggbb`); the frame shown, if any, is gone.
    pub(super) fn paint_color(&mut self, shm: &Shm, color: u32) -> Result<(), &'static str> {
        let size = if self.viewport.is_some() { (1, 1) } else { self.buffer_size().ok_or("not configured")? };
        let mut pool = RawPool::new(pool_len(size)?, shm).map_err(|_| "pool")?;
        let px = color.to_le_bytes();
        for chunk in pool.mmap().as_chunks_mut::<4>().0 {
            *chunk = px;
        }
        let buffer = create_buffer(&mut pool, size)?;
        self.attach(&buffer, size);
        buffer.destroy();
        self.shown = None;
        Ok(())
    }

    /// `frame` over the whole surface, named `name`: its buffer attached, damaged and committed
    /// (the compositor has its copy at the commit). `size` is the buffer size the surface needs.
    pub(super) fn show(&mut self, frame: &Frame, name: &str) {
        self.attach(&frame.buffer, frame.size);
        self.shown = Some((frame.size, name.into()));
    }

    fn attach(&mut self, buffer: &WlBuffer, (w, h): Size) {
        let surface = self.layer.wl_surface();
        match (&self.viewport, self.logical) {
            (Some(viewport), Some((lw, lh))) => viewport.set_destination(lw.max(1) as i32, lh.max(1) as i32),
            _ => surface.set_buffer_scale(self.scale),
        }
        surface.attach(Some(buffer), 0, 0);
        // `create_buffer` checked both fit an i32.
        surface.damage_buffer(0, 0, w as i32, h as i32);
        self.layer.commit();
    }
}

/// The byte length of a pool of `size` XRGB8888 pixels. `wl_shm.create_pool` takes an i32 (sctk
/// casts without a check): a frame over `i32::MAX` bytes, or an empty one, is refused here.
pub(super) fn pool_len((w, h): Size) -> Result<usize, &'static str> {
    let len = (u64::from(w) * u64::from(h)).checked_mul(4).and_then(|n| i32::try_from(n).ok());
    match len {
        Some(n) if n > 0 => Ok(n as usize),
        _ => Err("frame size"),
    }
}

impl Frame {
    /// A pool of exactly `size` wide and high XRGB8888 pixels, its one buffer made; `fill`
    /// writes the pixels into the pool's pages, the one copy the compositor shows.
    pub fn new(shm: &impl ProvidesBoundGlobal<wl_shm::WlShm, 1>, size: Size, fill: &dyn Fn(&mut [u8])) -> Result<Frame, &'static str> {
        let len = pool_len(size)?;
        let mut pool = RawPool::new(len, shm).map_err(|_| "pool")?;
        fill(&mut pool.mmap()[..len]);
        let buffer = create_buffer(&mut pool, size)?;
        Ok(Frame { _pool: pool, buffer, size })
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

/// `pool`'s one buffer of `size`.
fn create_buffer(pool: &mut RawPool, (w, h): Size) -> Result<WlBuffer, &'static str> {
    let (iw, ih) = (i32::try_from(w).map_err(|_| "size")?, i32::try_from(h).map_err(|_| "size")?);
    Ok(pool.create_buffer_raw(0, iw, ih, iw.checked_mul(4).ok_or("size")?, wl_shm::Format::Xrgb8888, Arc::new(Unwatched)))
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        // The viewport before its surface (the layer surface goes with the field).
        if let Some(viewport) = &self.viewport {
            viewport.destroy();
        }
    }
}
