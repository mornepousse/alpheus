//! `Redraw`, what a surface must do before it paints: resize, wait for its configure, size its pool.

/// What a redraw does with the box (pure decision).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redraw {
    /// New logical size: set_size + commit; the compositor's configure redraws.
    Resize(u32, u32),
    Draw,
    /// Not configured yet: the first configure draws.
    Wait,
}

pub fn plan_redraw(current: (u32, u32), wanted: (u32, u32), configured: bool) -> Redraw {
    if current != wanted {
        Redraw::Resize(wanted.0, wanted.1)
    } else if configured {
        Redraw::Draw
    } else {
        Redraw::Wait
    }
}

/// The size a configure imposes, when it is not the one asked: a 0
/// dimension is "the client's choice", i.e. what was asked.
pub fn plan_configure(asked: (u32, u32), configured: (u32, u32)) -> Option<(u32, u32)> {
    let w = if configured.0 == 0 { asked.0 } else { configured.0 };
    let h = if configured.1 == 0 { asked.1 } else { configured.1 };
    ((w, h) != asked).then_some((w, h))
}

/// Bytes the box's shared-memory pool must carry: two buffers of its own
/// frame (`pick_buffer` alternates between them so a redraw never waits on
/// the compositor still holding the previous one), plus a small, fixed
/// share per output for that output's scrim — a 1×1 buffer, a handful of
/// real bytes, rounded up generously for wl_shm's own per-slot bookkeeping.
/// The box and every scrim share this one pool (`Scrim::show`'s `pool`
/// argument is `OpenLauncher::pool`, the same value): sizing it for the box
/// alone left a scrim with nowhere to allocate its buffer on a multi-output
/// session.
///
/// SlotPool rounds each slot up to 64 bytes: each frame is counted rounded, or the second buffer
/// would miss by a few bytes and the pool would double at the first redraw.
pub fn pool_size(frame_bytes: usize, outputs: usize) -> usize {
    2 * frame_bytes.next_multiple_of(64) + 64 * outputs
}
