//! The box's draw: the frame the model renders, painted into the box's buffer and committed.

use super::*;

impl App {
    pub(super) fn launcher_draw(&mut self) {
        let height = self.bar.config.height;
        let App { launcher, fonts, roles, .. } = self;
        let Some(open) = launcher.as_mut() else { return };
        if !open.configured {
            return;
        }
        let e = open.scale.max(1);
        let row_height = height * e as u32;
        let rows = view::render_with(&open.model, &open.layout, fonts);
        if open.last.as_ref() == Some(&rows) {
            // Back to the frame on screen while a draw waited: nothing left to draw.
            open.waiting = false;
            return;
        }
        let (w, h) = (open.size.0 * e as u32, open.size.1 * e as u32);
        let OpenLauncher { buffers, pool, box_layer, waiting, .. } = open;
        let used = match pick_buffer_or_wait(buffers, pool, w, h) {
            Pick::Buffer(i) => i,
            Pick::Wait => {
                *waiting = true;
                return;
            }
            Pick::Failed => return,
        };
        *waiting = false;
        let Some(px) = buffers[used].0.canvas(pool) else {
            log(&format!("launcher buffer {w}×{h}: unexpectedly busy"));
            return;
        };
        // A Tools question waiting for its second Enter turns the frame urgent; its row changes
        // with it, so the `last` check above never skips that frame.
        fonts.paint_boxed(&rows, roles, px, w, h, row_height, e, view::frame_ink(&open.model));
        let surface = box_layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        box_layer.commit();
        open.last = Some(rows);
        if !open.shown_logged {
            open.shown_logged = true;
            let place = open.output_name.as_deref().unwrap_or("the compositor's choice of output");
            log(&format!("launcher shown on {place} ({w}×{h} px) in {} µs", open.requested_at.elapsed().as_micros()));
        }
    }
}
