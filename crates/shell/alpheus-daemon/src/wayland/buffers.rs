//! The bar's shared-memory buffers: the pool's size and when it shrinks.
//!
//! It also says which buffer a frame paints into, and when a draw waits for the compositor's release.
//!
//! See: docs/decisions.md.

use smithay_client_toolkit::reexports::client::protocol::wl_shm;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

use alpheus_base::log::write as log;

/// Starting pool size (`App::new`): never taken back below this, so as not
/// to keep recreating the pool around a tiny screen or when it's already at
/// its floor size.
pub(super) const POOL_FLOOR: usize = 64 * 1024;
/// A pool that exceeds what the remaining surfaces need by this factor (or
/// more) is judged clearly oversized.
pub(super) const POOL_OVERSIZE_FACTOR: usize = 4;

/// What `draw` should do about a surface's persisted SHM buffers, given
/// each previous buffer's physical size and whether the compositor still
/// has it (`busy`, i.e. not yet released), and the size now `needed`.
///
/// wlroots compositors (sway, Hyprland) keep the surface's CURRENTLY
/// DISPLAYED buffer locked until a newer one is committed — only then do
/// they release the previous one. A single persisted buffer is therefore
/// busy right up to the moment a new one replaces it: checked right
/// before that replacement, it is always busy, never reusable. Keeping
/// two buffers breaks the deadlock: whichever one isn't currently on
/// screen is free, so in steady state the daemon alternates between the
/// two, painting into whichever was just released, with no further
/// allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BufferPlan {
    /// A previous buffer (at this index) already matches `needed` and is
    /// free: paint into it again.
    Reuse(usize),
    /// No previous buffer matches `needed` at all (none yet, or a resize):
    /// every one of them is useless now, whether busy or not.
    Resize,
    /// Every previous buffer matches `needed`, but all are still busy:
    /// allocate one more rather than paint into a busy buffer. In steady
    /// state this only ever happens once (growing from one buffer to two);
    /// a compositor slow enough to need a third is handled (the caller
    /// prunes down to two again), just not optimized for.
    Grow,
}

/// What `pick_buffer_or_wait` found.
pub(crate) enum Pick {
    Buffer(usize),
    /// Both buffers still held by the compositor: draw again once one is released.
    Wait,
    /// An allocation failure (logged).
    Failed,
}

/// Bytes needed for a surface's buffer, `width` logical cells wide, at
/// `scale`, for a bar `height` logical px tall (same computation as `draw`:
/// ARGB8888, 4 bytes per physical pixel).
pub(super) fn buffer_size(width: u32, height: u32, scale: i32) -> usize {
    let e = scale.max(1) as usize;
    (width as usize * e) * (height as usize * e) * 4
}

/// Should the pool (currently `current` bytes) be recreated for the
/// remaining surfaces, whose needs (in bytes) are `needs`? Returns the
/// target size if so, `None` otherwise. `SlotPool::resize` (wl_shm) can only
/// grow, never shrink: the only way to return a large screen's memory once
/// it's unplugged is to recreate the pool, smaller. This is only done when
/// clearly worthwhile (`POOL_OVERSIZE_FACTOR`), so as not to recreate it at
/// the slightest size fluctuation.
///
/// The need is the SUM of `needs`, not its maximum: the pool carries every
/// surface's buffer AT THE SAME TIME (one per screen), not a single buffer
/// reused in rotation — a pool sized for the largest surface alone would be
/// too small as soon as a second one also needs room.
pub(super) fn target_pool(current: usize, needs: &[usize]) -> Option<usize> {
    if needs.is_empty() {
        // No surface left at all: at minimum, return to the floor.
        return (current > POOL_FLOOR).then_some(POOL_FLOOR);
    }
    let required = needs.iter().copied().sum::<usize>().max(POOL_FLOOR);
    if current > required.saturating_mul(POOL_OVERSIZE_FACTOR) {
        // Margin (double) so as not to recreate it again right away.
        Some(required.saturating_mul(2))
    } else {
        None
    }
}

/// Pure decision, testable with no Wayland connection at all: a resize
/// always discards every previous buffer, whether free or busy, since a
/// buffer of the wrong size is useless either way.
pub(super) fn plan_buffer(previous: &[((u32, u32), bool)], needed: (u32, u32)) -> BufferPlan {
    if previous.is_empty() || previous.iter().any(|(size, _)| *size != needed) {
        return BufferPlan::Resize;
    }
    match previous.iter().position(|(_, busy)| !busy) {
        Some(i) => BufferPlan::Reuse(i),
        None => BufferPlan::Grow,
    }
}

/// Whether a draw opting in (`pick_buffer_or_wait`: the launcher's box) must wait for a release
/// rather than allocate: `plan_buffer` says Grow while two buffers already exist. Back-to-back
/// redraws (a key held, steps sent in a burst) otherwise allocate a third buffer each time while
/// the dropped busy ones still hold their slots, and the SlotPool doubles (it never shrinks).
pub(super) fn waits_for_release(previous: &[((u32, u32), bool)], needed: (u32, u32)) -> bool {
    previous.len() >= 2 && plan_buffer(previous, needed) == BufferPlan::Grow
}

/// `pick_buffer`, except that with two buffers both busy it allocates nothing and says `Wait`:
/// the caller redraws after the next release (the launcher, `OpenLauncher::redraw_due`). The other
/// surfaces (bar, popups, bubbles, OSD) keep `pick_buffer`'s third buffer: they redraw on model
/// changes that do not come in bursts of keys.
pub(crate) fn pick_buffer_or_wait(buffers: &mut Vec<(Buffer, u32, u32)>, pool: &mut SlotPool, w: u32, h: u32) -> Pick {
    let states: Vec<((u32, u32), bool)> = buffers.iter().map(|(b, bw, bh)| ((*bw, *bh), b.slot().has_active_buffers())).collect();
    if waits_for_release(&states, (w, h)) {
        return Pick::Wait;
    }
    match pick_buffer(buffers, pool, w, h) {
        Some(i) => Pick::Buffer(i),
        None => Pick::Failed,
    }
}

/// Whether one of `buffers` is free (released by the compositor).
pub(crate) fn any_buffer_free(buffers: &[(Buffer, u32, u32)]) -> bool {
    buffers.iter().any(|(b, _, _)| !b.slot().has_active_buffers())
}

/// Whether a surface may carry the tray's frame request (`tray_sync`):
/// configured, and currently holding at least one attached buffer from the
/// live pool — never one `draw()` skipped (not yet sized, an allocation
/// failure) or whose buffers a pool shrink (`shrink_pool_if_needed`) just
/// forgot (2026-10-06: `s.last` alone can stay stale across a
/// shrink, while `s.buffers` correctly empties with it). Picking an
/// ineligible surface would mean the compositor never fires a frame
/// callback (nothing attached to repaint), blocking the tray's frame ask
/// forever. Nor a bar waiting for the configure of a new placement (`Surface.placing`): its
/// attached buffer has the old size, and the commit would show it under the new placement.
pub(crate) fn eligible_for_frame(configured: bool, has_buffer: bool, placing: bool) -> bool {
    configured && has_buffer && !placing
}

/// Allocates a fresh ARGB8888 buffer `width` × `height` physical px in
/// `pool` (same format and stride computation everywhere a buffer is
/// created, whether on first draw, resize, or growing to a second buffer).
pub(super) fn new_buffer(pool: &mut SlotPool, width: u32, height: u32) -> Result<Buffer, &'static str> {
    pool.create_buffer(width as i32, height as i32, width as i32 * 4, wl_shm::Format::Argb8888)
        .map(|(buffer, _)| buffer)
        .map_err(|e| alpheus_base::log::error_word(&e))
}

/// Which of `buffers` to paint a `w` × `h` physical frame into, allocating
/// from `pool` when `plan_buffer` says so; None on an allocation failure
/// (logged). Shared by the bar's surfaces and the launcher's box.
pub(crate) fn pick_buffer(buffers: &mut Vec<(Buffer, u32, u32)>, pool: &mut SlotPool, w: u32, h: u32) -> Option<usize> {
    let states: Vec<((u32, u32), bool)> = buffers.iter().map(|(b, bw, bh)| ((*bw, *bh), b.slot().has_active_buffers())).collect();
    match plan_buffer(&states, (w, h)) {
        BufferPlan::Resize => {
            buffers.clear();
            match new_buffer(pool, w, h) {
                Ok(buffer) => buffers.push((buffer, w, h)),
                Err(why) => {
                    log(&format!("buffer {w}×{h}: {why}"));
                    return None;
                }
            }
            Some(0)
        }
        BufferPlan::Grow => {
            match new_buffer(pool, w, h) {
                Ok(buffer) => buffers.push((buffer, w, h)),
                Err(why) => {
                    log(&format!("buffer {w}×{h}: {why}"));
                    return None;
                }
            }
            // Two buffers are enough to alternate forever in steady state
            // (see `BufferPlan`'s doc): a third was only ever allocated
            // because neither existing one was free yet. Drop the oldest
            // rather than let the list grow without bound in a pathological
            // case (a compositor slower still to release) — safe even if
            // it's still busy (`Buffer`'s own drop defers its destruction to
            // the eventual release).
            while buffers.len() > 2 {
                buffers.remove(0);
            }
            Some(buffers.len() - 1)
        }
        BufferPlan::Reuse(i) => Some(i),
    }
}
