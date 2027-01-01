//! A bar surface's life on its output: placed when the output appears, dropped when it goes.
//!
//! Its pool shrinks when a screen leaves, and it is drawn when its grid changed.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use super::damage::{Damage, damage};
use super::placing::{self, still_placing};
use super::restore::bar_visibility_change;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::placement::band_inset;
use alpheus_bar::paint;
use alpheus_bar::paint::background::Background;
use alpheus_bar::paint::bar_frame::BarFrame;
use alpheus_bar::paint::bar_geometry::BarGeometry;
use alpheus_bar::paint::rect::Rect;
use alpheus_bar::state::bar::Bar;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::reexports::client::protocol::wl_output;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Proxy, QueueHandle};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

use crate::wayland::app::App;
use crate::wayland::app::surface::Surface;
use crate::wayland::buffers::{buffer_size, pick_buffer, target_pool};
use alpheus_base::log::write as log;
use alpheus_paint::overlay;

impl Surface {
    /// The compositor's configure, noted: the size, the end of a style switch's hold, the first one
    /// seen. True when it was this surface's first.
    pub(in crate::wayland) fn apply_configure(&mut self, size: (u32, u32)) -> bool {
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
    pub(in crate::wayland) fn place(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let info = self.outputs.info(&output);
        let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_default();
        let scale = info.map_or(1, |i| i.scale_factor);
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
            frame: BarFrame::default(),
            opaque: Vec::new(),
            opaque_failing: false,
        });
    }

    /// Returns the removed surface's output, so the caller can decide to
    /// restore the bar onto it (see `closed`) if it still exists.
    pub(in crate::wayland) fn remove(&mut self, i: usize) -> wl_output::WlOutput {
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
    pub(in crate::wayland) fn shrink_pool_if_needed(&mut self) {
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

    pub(in crate::wayland) fn draw(&mut self, i: usize) {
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
        let Some((used, same_size)) = pick_buffer_sized(&mut s.buffers, pool, w, h) else { return };
        // Expected to succeed (`plan_buffer` already checked free-ness for
        // `Reuse`, and a buffer fresh out of `new_buffer` is always
        // inactive): `None` here is defensive, never seen in practice.
        let Some(pixels) = s.buffers[used].0.canvas(pool) else {
            log(&format!("buffer {w}×{h}: unexpectedly busy right after allocation or reuse"));
            return;
        };
        // `last` cleared (a reload, new fonts, a resize): nothing of the old frame holds.
        if s.last.is_none() {
            s.frame.forget();
        }
        s.frame.paint(fonts, &grid, roles, &bar_background(bar, &s.name, &theme.settings, &grid), pixels, (w, h, e));
        let geometry = BarGeometry {
            width: s.width,
            height: bar.config.height,
            advance: fonts.advance(e),
            scale: e,
            split: grid.split(),
            centred: grid.centred(),
        };
        tell_opaque(s, compositor, opaque_scratch, (bar.style, &grid, &geometry));
        let surface = s.layer.wl_surface();
        surface.set_buffer_scale(e);
        let changed = damage(bar.style, s.last.as_ref(), &grid, fonts.advance(e), (w, h), same_size);
        send_damage(surface, changed.covering(s.frame.repainted()), (w, h));
        if s.buffers[used].0.attach_to(surface).is_err() {
            s.frame.forget(); // never shown: the next damage must not count from it
            return;
        }
        s.layer.commit();
        s.last = Some(grid);
    }

    /// `alpheus-launch --bar toggle|show|hide`: destroys every bar surface when hiding (releasing
    /// their exclusive zones, open popups, hover tooltip timer and oversized SHM pool), or places
    /// them again on every known output when showing. Idempotent when already in that state.
    pub(crate) fn bar_verb(&mut self, qh: &QueueHandle<Self>, verb: BarVerb) -> Reply {
        let Some(hide) = bar_visibility_change(self.bar_hidden, verb) else {
            return Reply::Done;
        };
        if hide {
            self.bar_hidden = true;
            self.pending_restore.clear();
            self.awaiting_configure.clear();
            let c = self.hover.cancel();
            self.hover_apply(c);
            while !self.surfaces.is_empty() {
                self.remove(self.surfaces.len() - 1);
            }
            log("bar: hidden");
        } else {
            self.bar_hidden = false;
            let outputs: Vec<wl_output::WlOutput> = self.outputs.outputs().collect();
            for output in outputs {
                if !self.surfaces.iter().any(|s| s.output == output) {
                    self.place(qh, output);
                }
            }
            log("bar: shown");
        }
        Reply::Done
    }
}

/// The compositor skips blending what the style paints opaque: told again only when it changes
/// (a new width, style or block layout).
fn tell_opaque(
    s: &mut Surface,
    compositor: &CompositorState,
    scratch: &mut Vec<Rect>,
    (style, grid, geometry): (BarStyle, &Grid, &BarGeometry),
) {
    paint::bar_geometry::opaque_rects(style, grid.groups(), geometry, scratch);
    let surface = s.layer.wl_surface();
    let sent = send_opaque(
        &mut s.opaque,
        scratch,
        |rects| {
            let region = Region::new(compositor)?;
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
}

/// `pick_buffer`, and whether the buffers held were all of this size already: a frame into a
/// buffer of another size (a resize, a rescale, a pool recreated) is shown whole, since what the
/// compositor holds is not that size.
fn pick_buffer_sized(buffers: &mut Vec<(Buffer, u32, u32)>, pool: &mut SlotPool, w: u32, h: u32) -> Option<(usize, bool)> {
    let same_size = !buffers.is_empty() && buffers.iter().all(|(_, bw, bh)| (*bw, *bh) == (w, h));
    pick_buffer(buffers, pool, w, h).map(|used| (used, same_size))
}

/// Tells the compositor what `damage` says changed in the `w` × `h` buffer just attached.
fn send_damage(surface: &WlSurface, damage: Damage, (w, h): (u32, u32)) {
    match damage {
        Damage::Nothing => {}
        Damage::Full => surface.damage_buffer(0, 0, w as i32, h as i32),
        Damage::Spans(spans) => {
            for (x, width) in spans {
                surface.damage_buffer(x as i32, 0, width as i32, h as i32);
            }
        }
    }
}

/// Text logged for an output: its Wayland name if known, otherwise a
/// readable fallback with its protocol id — a `wl_output` older than
/// protocol version 4 does not announce a name, and "bar placed on " (empty)
/// says nothing to whoever reads the log. Pure function (the rest,
/// `log_name`, derives the id from the real `wl_output`): testable with no
/// Wayland connection.
pub(in crate::wayland) fn log_text(name: &str, id: u32) -> String {
    if name.is_empty() { format!("an output with no name (id {id})") } else { name.to_string() }
}

fn log_name(name: &str, output: &wl_output::WlOutput) -> String {
    log_text(name, output.id().protocol_id())
}

/// Whether bar `draw` may paint: configured, with a width, and not waiting for the configure of a
/// new placement.
pub(in crate::wayland) fn drawable(configured: bool, width: u32, placing: bool) -> bool {
    configured && width != 0 && !placing
}

/// Sends `wanted` as a surface's opaque region when it differs from the one last `sent`, then
/// records it: `set` makes and sets the region. When that fails, `clear` withdraws the surface's
/// claim, so a stale region never covers what is now transparent, and nothing is recorded as sent:
/// the next frame tries again.
pub(in crate::wayland) fn send_opaque<E>(
    sent: &mut Vec<Rect>,
    wanted: &mut Vec<Rect>,
    set: impl FnOnce(&[Rect]) -> Result<(), E>,
    clear: impl FnOnce(),
) -> Result<(), E> {
    if *wanted == *sent {
        return Ok(());
    }
    match set(wanted) {
        Ok(()) => {
            std::mem::swap(sent, wanted);
            Ok(())
        }
        Err(e) => {
            clear();
            sent.clear();
            Err(e)
        }
    }
}

/// Records whether the last attempt `failed` in `failing`; true only for the first failure after a
/// success (or ever): what is logged, so a region that keeps failing never floods the log.
pub(in crate::wayland) fn first_failure(failing: &mut bool, failed: bool) -> bool {
    let first = failed && !*failing;
    *failing = failed;
    first
}

/// The background a bar paints with: the bar's style and module colours (set by the wiring from
/// theme.toml), the theme's opacity, the grid's blocks.
pub(crate) fn bar_background<'a>(bar: &Bar, output: &str, settings: &ThemeSettings, grid: &'a Grid) -> Background<'a> {
    bar.background(output, settings.opacity, grid)
}
