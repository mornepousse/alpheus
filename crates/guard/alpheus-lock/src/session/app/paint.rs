//! The painting of `App`: the stretched pixel, the content box and the buffer retries.
//!
//! It holds the whole-output fallback and the stale-buffer retry. Moved out of `session.rs` to keep it under the size ceiling; the code is
//! unchanged (three methods gain `pub(super)` to stay reachable from the parent).

use super::*;
use crate::session::buffer_plan::{BufferPlan, plan_buffer};

impl App {
    /// Shows surface `i`'s background: the shared pixel stretched to the output, or (no viewporter)
    /// a whole-output buffer.
    pub(super) fn paint(&mut self, i: usize) {
        match self.background {
            Background::Stretched { .. } => self.stretch(i),
            Background::WholeOutput => self.paint_whole_output(i),
        }
    }

    /// The shared 1x1 buffer on surface `i`, its viewport at the output's size: a new configure
    /// (a new mode) stretches it again at once.
    fn stretch(&mut self, i: usize) {
        let App { surfaces, shm, painter, pixel, .. } = self;
        let Some(s) = surfaces.get_mut(i) else { return };
        let (w, h) = s.size;
        let Some(viewport) = s.viewport.as_ref() else { return };
        if w == 0 || h == 0 {
            return; // before the first configure: never commit (commit_before_first_ack)
        }
        if pixel.is_none() {
            match make_pixel(shm, painter.bar_bg()) {
                Ok(p) => *pixel = Some(p),
                Err(err) => {
                    log(&format!("{}: no background buffer: {err}", s.name));
                    return;
                }
            }
        }
        let Some(pixel) = pixel.as_ref() else { return };
        viewport.set_destination(w as i32, h as i32);
        let surface = s.lock_surface.wl_surface();
        if !s.attached {
            surface.attach(Some(pixel.buffer.wl_buffer()), 0, 0);
            surface.damage_buffer(0, 0, 1, 1);
            s.attached = true;
        }
        surface.commit();
    }

    /// The content box's physical size at `scale`, rounded up to a whole number of logical px (the
    /// compositor refuses a buffer that is not a multiple of its scale); None without fonts.
    fn box_at(painter: &mut Painter, scale: i32) -> Option<(u32, u32)> {
        let e = scale.max(1) as u32;
        painter.content_size(scale).map(|(w, h)| (w.next_multiple_of(e), h.next_multiple_of(e)))
    }

    /// Surface `i`'s content: centred (the position applies with the parent's next commit), painted
    /// whole into one of at most two buffers of the box's size, committed alone.
    pub(super) fn paint_content(&mut self, i: usize) {
        let active = self.active();
        let App { surfaces, shm, painter, time, date, field, caps, layouts, layout_index, .. } = self;
        let Some(s) = surfaces.get_mut(i) else { return };
        let (w, h) = s.size;
        let e = s.scale.max(1);
        let ue = e as u32;
        let Some(c) = s.content.as_mut() else { return };
        if w == 0 || h == 0 {
            return; // before the first configure: nothing to centre in
        }
        let Some(want) = Self::box_at(painter, e) else { return };
        // Never negative: a box larger than the output starts at the corner and is clipped.
        c.sub.set_position(layout::centred(w, want.0 / ue) as i32, layout::centred(h, want.1 / ue) as i32);
        let Some(index) = pick_buffer(c, shm, want, &s.name) else { return };
        let Some(pool) = c.pool.as_mut() else { return };
        let Some(painted) = c.buffers.get_mut(index) else { return };
        let Some(px) = painted.buffer.canvas(pool) else {
            log(&format!("{}: buffer unexpectedly busy", s.name));
            return;
        };
        let on_field = Some(i) == active;
        let view = View {
            time: time.as_str(),
            date: date.as_str(),
            field: on_field.then(|| field.show()),
            caps: *caps,
            layout: on_field.then(|| keymap::active_layout(layouts, *layout_index)).flatten(),
            detail: if on_field { field.detail() } else { None },
        };
        painter.content(px, want.0, want.1, e, &view);
        c.surface.set_buffer_scale(e);
        c.surface.damage_buffer(0, 0, want.0 as i32, want.1 as i32);
        if painted.buffer.attach_to(&c.surface).is_err() {
            return;
        }
        c.stale = false;
        c.surface.commit();
    }

    /// Repaints what found both buffers held: after a dispatch, so the compositor's release (an event
    /// that wakes the loop) has been read. Nothing is stale at rest, so this costs a scan of the outputs.
    pub(super) fn retry_stale(&mut self) {
        for i in 0..self.surfaces.len() {
            if self.surfaces[i].stale {
                self.paint(i);
            }
            if self.surfaces[i].content.as_ref().is_some_and(|c| c.stale) {
                self.paint_content(i);
            }
        }
    }

    /// Without `wp_viewporter`: one bar_bg buffer the size of the output (physical px), at most
    /// `MAX_BUFFERS` from one pool. The only place a buffer is sized from the output.
    fn paint_whole_output(&mut self, i: usize) {
        let App { surfaces, shm, painter, .. } = self;
        let Some(s) = surfaces.get_mut(i) else { return };
        let (w, h) = s.size;
        if w == 0 || h == 0 {
            return; // before the first configure: never commit (commit_before_first_ack)
        }
        let e = s.scale.max(1);
        let ue = e as u32;
        let (pw, ph) = (w.saturating_mul(ue), h.saturating_mul(ue));
        let pool = match s.pool.as_mut() {
            Some(p) => p,
            None => match SlotPool::new(pw as usize * ph as usize * 4, shm) {
                Ok(p) => s.pool.insert(p),
                Err(err) => {
                    log(&format!("{}: no shm pool: {err}", s.name));
                    return;
                }
            },
        };
        // At most MAX_BUFFERS of them.
        let mut states = [((0, 0), false); MAX_BUFFERS];
        for (slot, b) in states.iter_mut().zip(&s.buffers) {
            *slot = (b.size, b.buffer.slot().has_active_buffers());
        }
        let index = match plan_buffer(states.get(..s.buffers.len().min(MAX_BUFFERS)).unwrap_or(&[]), (pw, ph)) {
            BufferPlan::Reuse(k) => k,
            BufferPlan::Wait => {
                s.stale = true;
                return;
            }
            plan => {
                if plan == BufferPlan::Restart {
                    s.buffers.clear();
                }
                match pool.create_buffer(pw as i32, ph as i32, pw as i32 * 4, wl_shm::Format::Argb8888) {
                    Ok((buffer, _)) => s.buffers.push(Painted { buffer, size: (pw, ph) }),
                    Err(err) => {
                        log(&format!("{}: no buffer {pw}x{ph}: {err}", s.name));
                        return;
                    }
                }
                s.buffers.len() - 1
            }
        };
        let Some(painted) = s.buffers.get_mut(index) else { return };
        let Some(px) = painted.buffer.canvas(pool) else {
            log(&format!("{}: buffer unexpectedly busy", s.name));
            return;
        };
        fill_rows(px, pw, 0, ph, painter.bar_bg());
        let surface = s.lock_surface.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, pw as i32, ph as i32);
        s.stale = painted.buffer.attach_to(surface).is_err();
        if !s.stale {
            surface.commit();
        }
    }
}

/// The content buffer to paint next, of size `want`: one of the surface's (its pool made on the
/// first use, a new scale dropping the old ones), or a new one. None when the compositor still holds
/// both (the surface is marked stale and painted again later) or when the pool or buffer fails.
fn pick_buffer(c: &mut Content, shm: &Shm, want: (u32, u32), name: &str) -> Option<usize> {
    if c.buffers.iter().any(|b| b.size != want) {
        // A new scale: the pool of the old size goes with its buffers.
        c.buffers.clear();
        c.pool = None;
    }
    let pool = match c.pool.as_mut() {
        Some(p) => p,
        None => match SlotPool::new(want.0 as usize * want.1 as usize * 4 * MAX_BUFFERS, shm) {
            Ok(p) => c.pool.insert(p),
            Err(err) => {
                log(&format!("{name}: no shm pool: {err}"));
                return None;
            }
        },
    };
    let mut states = [((0, 0), false); MAX_BUFFERS];
    for (slot, b) in states.iter_mut().zip(&c.buffers) {
        *slot = (b.size, b.buffer.slot().has_active_buffers());
    }
    match plan_buffer(states.get(..c.buffers.len().min(MAX_BUFFERS)).unwrap_or(&[]), want) {
        BufferPlan::Reuse(k) => Some(k),
        BufferPlan::Wait => {
            c.stale = true;
            None
        }
        BufferPlan::Add | BufferPlan::Restart => {
            match pool.create_buffer(want.0 as i32, want.1 as i32, want.0 as i32 * 4, wl_shm::Format::Argb8888) {
                Ok((buffer, _)) => c.buffers.push(Painted { buffer, size: want }),
                Err(err) => {
                    log(&format!("{name}: no content buffer: {err}"));
                    return None;
                }
            }
            Some(c.buffers.len() - 1)
        }
    }
}
