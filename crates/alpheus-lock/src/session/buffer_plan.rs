//! `BufferPlan`, which buffer a paint takes, and the choice of it.

use crate::session::app::MAX_BUFFERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferPlan {
    Reuse(usize),
    Add,
    /// Both are held by the compositor: paint nothing, the next paint retries (never a third).
    Wait,
    /// The size changed: drop them all, then add.
    Restart,
}

/// Which buffer to paint, from each buffer's (size, still held by the compositor).
pub fn plan_buffer(buffers: &[((u32, u32), bool)], want: (u32, u32)) -> BufferPlan {
    if buffers.iter().any(|(size, _)| *size != want) {
        return BufferPlan::Restart;
    }
    if let Some(i) = buffers.iter().position(|(_, busy)| !busy) {
        return BufferPlan::Reuse(i);
    }
    if buffers.len() < MAX_BUFFERS { BufferPlan::Add } else { BufferPlan::Wait }
}
