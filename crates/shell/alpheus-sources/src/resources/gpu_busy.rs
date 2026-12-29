//! `GpuBusy`, the GPU usage in percent, and how it was read.

/// GPU usage, percent: the busy share the driver reports (amdgpu), or one minus the idle share
/// (`idle_based`, Intel's estimate, labelled `active` in the popup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuBusy {
    pub percent: u8,
    pub idle_based: bool,
}
