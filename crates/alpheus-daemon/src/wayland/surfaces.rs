//! A bar surface's life on its output: placed when the output appears, dropped when it goes, its
//! pool shrunk when a screen leaves, and drawn when its grid changed.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use super::*;
use alpheus_paint::overlay;

impl Surface {
    /// The compositor's configure, noted: the size, the end of a style switch's hold, the first one
    /// seen. True when it was this surface's first.
    pub(super) fn apply_configure(&mut self, size: (u32, u32)) -> bool {
        let first = !self.configured;
        // Any configure but the answer to an earlier placement ends a style switch's hold: paint
        // again, at the new size.
        let held = self.placing;
        self.placing = still_placing(self.placing, size.1, self.placed_from, self.answered);
        self.answered = self.answered.saturating_add(1);
        if (held && !self.placing) || self.width != size.0 {
            self.last = None;
        }
        self.width = size.0;
        self.configured = true;
        first
    }
}

impl App {
    pub(super) fn place(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let info = self.outputs.info(&output);
        let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_default();
        let scale = info.map(|i| i.scale_factor).unwrap_or(1);
        // The bar's style: set from theme.toml at startup and on reload.
        let placement = self.bar_placement(&output);
        let surface = self.compositor.create_surface(qh);
        let layer = self.layers.create_layer_surface(qh, surface, Layer::Top, Some("alpheus-bar"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
        placing::apply_placement(&self.compositor, &layer, &placement);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        log(&format!("bar placed on {}", log_name(&name, &output)));
        self.surfaces.push(Surface {
            output,
            name,
            layer,
            width: 0,
            scale,
            configured: false,
            placement,
            placing: false,
            placed_from: placement.surface_height,
            answered: 0,
            last: None,
            buffers: Vec::new(),
            opaque: Vec::new(),
            opaque_failing: false,
        });
    }

    /// Returns the removed surface's output, so the caller can decide to
    /// restore the bar onto it (see `closed`) if it still exists.
    pub(super) fn remove(&mut self, i: usize) -> wl_output::WlOutput {
        // A popup hanging from this bar goes first (its parent must outlive it): by this surface's
        // IDENTITY, never its `name` — `update_output` can rename it,
        // or another bar could share the name for a moment, and the wrong popup (or none) would
        // react, leaving a bar stuck `Exclusive`.
        let surface = self.surfaces[i].layer.wl_surface().clone();
        self.popup_output_gone(&surface);
        let s = self.surfaces.remove(i); // the surface is destroyed along with `s`
        log(&format!("bar removed from {}", log_name(&s.name, &s.output)));
        self.shrink_pool_if_needed();
        // A frame asked on this surface never comes now: ask it on another bar.
        if self.tray.clear_frame_of(s.layer.wl_surface()) {
            self.tray_sync();
        }
        // The focus going with this bar (a popup closed by Escape, the key still down, a release
        // deferred on it): the key-up and leave that would end the wait may never come. Not by
        // `is_alive`: `closed` holds the layer surface (and so its wl_surface) until it returns.
        if self.popup.forget_focus(&surface) {
            self.keyboard_release_deferred();
        }
        s.output
    }

    /// Recreates the pool at a size fitted to the remaining surfaces, if
    /// clearly oversized (see `target_pool`): without this, the peak
    /// footprint of a large unplugged screen stays in memory forever
    /// ("running on a potato").
    pub(super) fn shrink_pool_if_needed(&mut self) {
        let needs: Vec<usize> = self.surfaces.iter().map(|s| buffer_size(s.width, s.placement.surface_height, s.scale)).collect();
        if let Some(size) = target_pool(self.pool.len(), &needs) {
            match SlotPool::new(size, &self.shm) {
                Ok(p) => {
                    self.pool = p;
                    // Every surviving surface's persisted buffers belong to
                    // the pool just replaced (`Buffer::canvas` matches it by
                    // identity): drop them so the next redraw allocates
                    // fresh ones from the new pool, rather than an orphaned
                    // buffer silently failing to be reused forever.
                    for s in &mut self.surfaces {
                        s.buffers.clear();
                    }
                }
                Err(e) => log(&format!("pool {size}: {word}", word = alpheus_base::log::error_word(&e))),
            }
        }
    }

    pub(super) fn draw(&mut self, i: usize) {
        let App { surfaces, fonts, bar, roles, pool, theme, compositor, opaque_scratch, .. } = self;
        let s = &mut surfaces[i];
        if !drawable(s.configured, s.width, s.placing) {
            return;
        }
        let e = s.scale.max(1);
        // The surface: the bar, plus floating's shadow below it (`Placement::surface_height`).
        let (w, h) = (s.width * e as u32, s.placement.surface_height * e as u32);
        let grid = bar.grid(&s.name, overlay::cells::columns(w.saturating_sub(2 * band_inset(bar.style) * e as u32), fonts.advance(e)));
        if s.last.as_ref() == Some(&grid) {
            return; // nothing changed on this screen
        }
        let Some(used) = pick_buffer(&mut s.buffers, pool, w, h) else { return };
        // Expected to succeed (`plan_buffer` already checked free-ness for
        // `Reuse`, and a buffer fresh out of `new_buffer` is always
        // inactive): `None` here is defensive, never seen in practice.
        let Some(pixels) = s.buffers[used].0.canvas(pool) else {
            log(&format!("buffer {w}×{h}: unexpectedly busy right after allocation or reuse"));
            return;
        };
        fonts.paint_bar(&grid, roles, &bar_background(bar, &s.name, &theme.settings, &grid), pixels, w, h, e);
        let surface = s.layer.wl_surface();
        // The compositor skips blending what the style paints opaque: told again only
        // when it changes (a new width, style or block layout).
        let geometry = BarGeometry {
            width: s.width,
            height: bar.config.height,
            advance: fonts.advance(e),
            scale: e,
            split: grid.split(),
            centred: grid.centred(),
        };
        paint::opaque_rects(bar.style, grid.groups(), &geometry, opaque_scratch);
        let sent = send_opaque(
            &mut s.opaque,
            opaque_scratch,
            |rects| {
                let region = Region::new(&*compositor)?;
                for r in rects {
                    region.add(r.x, r.y, r.width, r.height);
                }
                surface.set_opaque_region(Some(region.wl_region()));
                Ok::<(), smithay_client_toolkit::error::GlobalError>(())
            },
            || surface.set_opaque_region(None),
        );
        if first_failure(&mut s.opaque_failing, sent.is_err())
            && let Err(e) = sent
        {
            log(&format!("opaque region: {word}", word = alpheus_base::log::error_word(&e)));
        }
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if s.buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        s.layer.commit();
        s.last = Some(grid);
    }
}
