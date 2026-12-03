//! A backdrop: the background layer surface of one output, showing the colour or a frame.
//!
//! The colour is a 1 x 1 shm buffer scaled to the output by a `wp_viewport` (a full-size buffer of
//! the colour with `set_buffer_scale` without `wp_viewporter`). A frame is copied into a fresh pool
//! of exactly its size, attached and committed, and the pool and its buffer are dropped at once
//! (swaybg's order): nothing of the image stays resident.
//!
//! Never:
//! - take the keyboard or the pointer (no keyboard, empty input region);
//! - keep a pool or a buffer after its commit;
//! - log a size, a name or a path.
//!
//! See: docs/superpowers/specs/2026-12-03-wallpaper-drawn-design.md.

use super::decode::Size;
use crate::wayland::App;
use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::backend::protocol::Message;
use smithay_client_toolkit::reexports::client::backend::{Backend, ObjectData, ObjectId};
use smithay_client_toolkit::reexports::client::protocol::{wl_output::WlOutput, wl_shm};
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

/// The buffer size of a surface of `logical` size at an integer `scale` (never below 1).
pub(crate) fn buffer_size((w, h): Size, scale: i32) -> Size {
    let s = scale.max(1) as u32;
    (w.saturating_mul(s), h.saturating_mul(s))
}

/// A buffer nobody listens to: `wl_buffer.release` is of no use to a pool dropped at once.
struct Unwatched;

impl ObjectData for Unwatched {
    fn event(self: Arc<Self>, _: &Backend, _: Message<ObjectId, OwnedFd>) -> Option<Arc<dyn ObjectData>> {
        None
    }
    fn destroyed(&self, _: ObjectId) {}
}

impl Backdrop {
    /// The surface for `output`, created uncommitted-content: its first commit asks the compositor
    /// for a size, and nothing is painted before the configure.
    pub fn new(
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
    pub fn buffer_size(&self) -> Option<Size> {
        self.logical.map(|l| buffer_size(l, self.scale))
    }

    /// The colour over the whole surface (`0xrrggbb`); the frame shown, if any, is gone.
    pub fn paint_color(&mut self, shm: &Shm, color: u32) -> Result<(), &'static str> {
        let size = if self.viewport.is_some() { (1, 1) } else { self.buffer_size().ok_or("not configured")? };
        let mut pool = RawPool::new(size.0 as usize * size.1 as usize * 4, shm).map_err(|_| "pool")?;
        let px = color.to_le_bytes();
        for chunk in pool.mmap().as_chunks_mut::<4>().0 {
            *chunk = px;
        }
        self.attach(&mut pool, size)?;
        self.shown = None;
        Ok(())
    }

    /// `pixels` (XRGB8888, `size` wide and high) over the whole surface, named `name`. `size` must
    /// be the buffer size the surface needs.
    #[expect(dead_code, reason = "painted by the decode thread's frames, in the next commit")]
    pub fn paint_frame(&mut self, shm: &Shm, size: Size, pixels: &[u8], name: &str) -> Result<(), &'static str> {
        if pixels.len() != size.0 as usize * size.1 as usize * 4 {
            return Err("frame size");
        }
        let mut pool = RawPool::new(pixels.len(), shm).map_err(|_| "pool")?;
        pool.mmap()[..pixels.len()].copy_from_slice(pixels);
        self.attach(&mut pool, size)?;
        self.shown = Some((size, name.into()));
        Ok(())
    }

    /// `pool`'s one buffer of `size` attached, damaged and committed; the buffer and the pool are
    /// dropped on return, the compositor having its copy at the commit.
    fn attach(&mut self, pool: &mut RawPool, (w, h): Size) -> Result<(), &'static str> {
        let (iw, ih) = (i32::try_from(w).map_err(|_| "size")?, i32::try_from(h).map_err(|_| "size")?);
        let buffer = pool.create_buffer_raw(0, iw, ih, iw.checked_mul(4).ok_or("size")?, wl_shm::Format::Xrgb8888, Arc::new(Unwatched));
        let surface = self.layer.wl_surface();
        match (&self.viewport, self.logical) {
            (Some(viewport), Some((lw, lh))) => viewport.set_destination(lw.max(1) as i32, lh.max(1) as i32),
            _ => surface.set_buffer_scale(self.scale),
        }
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, iw, ih);
        self.layer.commit();
        buffer.destroy();
        Ok(())
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        // The viewport before its surface (the layer surface goes with the field).
        if let Some(viewport) = &self.viewport {
            viewport.destroy();
        }
    }
}
