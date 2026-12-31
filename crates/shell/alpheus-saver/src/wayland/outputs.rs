//! Per-output fullscreen `LayerSurface`, double-buffered `SlotPool` and scene canvas.

use alpheus_common::local_time::clock::LocalTime;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_shm, wl_surface};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::Shm;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

use super::App;
use crate::banner::Banner;
use crate::log::write as log;
use crate::render::canvas::Canvas;
use crate::render::palette::Palette;
use crate::render::upscale::{blit, logical_size};
use crate::scenes::clock::{draw_clock, draw_preview_banner};
use crate::scenes::{Scene, SceneKind};

/// At most two buffers per output: one shown by the compositor, one painted next.
const MAX_BUFFERS: usize = 2;

/// Duration of the Bayer 4×4 cross-fade dissolve when switching scenes.
const TRANSITION_MS: u32 = 420;

struct SlotBuffer {
    buffer: Buffer,
    size: (u32, u32),
}

pub(crate) struct OutputSurface {
    pub(crate) output: wl_output::WlOutput,
    pub(crate) layer: LayerSurface,
    /// Logical size configured by the compositor (`(0, 0)` before first configure).
    pub(crate) size: (u32, u32),
    pub(crate) scale: i32,
    pool: Option<SlotPool>,
    buffers: Vec<SlotBuffer>,
    canvas: Canvas,
    prev_canvas: Canvas,
    transition_ms: u32,
    scene: Box<dyn Scene>,
}

impl OutputSurface {
    pub(crate) fn wl_surface(&self) -> &wl_surface::WlSurface {
        self.layer.wl_surface()
    }

    pub(crate) fn step(&mut self, dt_ms: u32) {
        if self.size.0 > 0 && self.size.1 > 0 {
            self.scene.step(dt_ms);
            self.transition_ms = self.transition_ms.saturating_sub(dt_ms);
        }
    }

    pub(crate) fn switch_scene(&mut self, kind: SceneKind, seed: u64, banner: &Banner) {
        if self.size.0 > 0 && self.size.1 > 0 {
            self.prev_canvas.copy_from(&self.canvas);
            self.transition_ms = TRANSITION_MS;
        }
        self.scene = kind.build(self.canvas.width(), self.canvas.height(), seed, banner);
    }

    /// Recomputes logical canvas dimensions for the current physical size & `pixel_size`.
    pub(crate) fn update_canvas_size(&mut self, pixel_size: u32, kind: SceneKind, seed: u64, banner: &Banner) {
        let (pw, ph) = self.physical_size();
        if pw == 0 || ph == 0 {
            return;
        }
        let cell = pixel_size.saturating_mul(self.scale.max(1) as u32).max(1);
        let (lw, lh) = logical_size(pw, ph, cell);
        if self.canvas.width() != lw || self.canvas.height() != lh || self.scene.kind() != kind {
            self.canvas.resize(lw, lh);
            self.transition_ms = 0;
            self.scene = kind.build(lw, lh, seed, banner);
        }
    }

    fn physical_size(&self) -> (u32, u32) {
        let e = self.scale.max(1) as u32;
        (self.size.0.saturating_mul(e), self.size.1.saturating_mul(e))
    }

    /// Renders the scene (and optional overlays) into the next free shm buffer and commits.
    pub(crate) fn paint(
        &mut self,
        shm: &Shm,
        pal: &Palette,
        pixel_size: u32,
        clock: Option<LocalTime>,
        show_banner: bool,
        kind: SceneKind,
    ) {
        let (pw, ph) = self.physical_size();
        if pw == 0 || ph == 0 {
            return;
        }
        let Some(buf_idx) = self.pick_buffer(shm, (pw, ph)) else {
            return;
        };
        let Some(pool) = self.pool.as_mut() else {
            return;
        };
        let Some(slot) = self.buffers.get_mut(buf_idx) else {
            return;
        };
        let Some(px) = slot.buffer.canvas(pool) else {
            return;
        };

        self.scene.draw(&mut self.canvas, pal);
        if self.transition_ms > 0 {
            let elapsed = TRANSITION_MS.saturating_sub(self.transition_ms);
            let progress_16 = (elapsed.saturating_mul(16) / TRANSITION_MS) as u8;
            self.canvas.dissolve_from(&self.prev_canvas, progress_16);
        }
        if let Some(t) = clock
            && !matches!(kind, SceneKind::Flipclock | SceneKind::Wordclock)
        {
            draw_clock(&mut self.canvas, pal, t);
        }
        if show_banner {
            draw_preview_banner(&mut self.canvas, pal, kind, pixel_size, clock.is_some());
        }

        let cell = pixel_size.saturating_mul(self.scale.max(1) as u32).max(1);
        blit(&self.canvas, px, pw, ph, cell);

        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(self.scale.max(1));
        surface.damage_buffer(0, 0, pw as i32, ph as i32);
        if slot.buffer.attach_to(surface).is_ok() {
            surface.commit();
        }
    }

    fn pick_buffer(&mut self, shm: &Shm, want: (u32, u32)) -> Option<usize> {
        if self.buffers.iter().any(|b| b.size != want) {
            self.buffers.clear();
            self.pool = None;
        }
        let frame_bytes = (want.0 as usize).saturating_mul(want.1 as usize).saturating_mul(4);
        if frame_bytes == 0 {
            return None;
        }
        if self.pool.is_none() {
            let Ok(p) = SlotPool::new(frame_bytes.saturating_mul(MAX_BUFFERS), shm) else {
                log("shm pool allocation failed");
                return None;
            };
            self.pool = Some(p);
        }
        let pool = self.pool.as_mut()?;
        // Reuse an idle buffer when one is free.
        if let Some(idx) = self.buffers.iter().position(|b| !b.buffer.slot().has_active_buffers()) {
            return Some(idx);
        }
        // Never allocate past `MAX_BUFFERS`: skip this frame if both buffers are still busy.
        if self.buffers.len() >= MAX_BUFFERS {
            return None;
        }
        let Ok((buffer, _)) = pool.create_buffer(want.0 as i32, want.1 as i32, (want.0 as i32).saturating_mul(4), wl_shm::Format::Argb8888)
        else {
            log("shm buffer allocation failed");
            return None;
        };
        self.buffers.push(SlotBuffer { buffer, size: want });
        Some(self.buffers.len() - 1)
    }
}

impl App {
    /// Creates a fullscreen overlay surface covering `output` if not already covered.
    pub(crate) fn cover_output(&mut self, qh: &QueueHandle<App>, output: wl_output::WlOutput) {
        if self.surfaces.iter().any(|s| s.output == output) {
            return;
        }
        let scale = self.outputs.info(&output).map_or(1, |i| i.scale_factor.max(1));
        let surface = self.compositor.create_surface(qh);
        let layer = self.layers.create_layer_surface(qh, surface, Layer::Overlay, Some("alpheus-saver"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_size(0, 0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();

        let seed = self.base_seed ^ (self.surfaces.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let scene = self.scene_kind.build(1, 1, seed, &self.banner);
        self.surfaces.push(OutputSurface {
            output,
            layer,
            size: (0, 0),
            scale,
            pool: None,
            buffers: Vec::new(),
            canvas: Canvas::new(1, 1),
            prev_canvas: Canvas::new(1, 1),
            transition_ms: 0,
            scene,
        });
    }
}
