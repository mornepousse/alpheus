//! `GpuDriver`, the drivers whose cards offer a usage figure without root.

/// The drivers whose cards offer a usage figure without root, in the order the automatic pick
/// prefers them; every other driver (evdi's monitor-only cards, NVIDIA's proprietary one) never wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuDriver {
    Amdgpu,
    I915,
    Xe,
}

impl GpuDriver {
    pub(super) const PREFERENCE: [GpuDriver; 3] = [GpuDriver::Amdgpu, GpuDriver::I915, GpuDriver::Xe];

    pub(super) fn from_name(name: &str) -> Option<GpuDriver> {
        match name {
            "amdgpu" => Some(GpuDriver::Amdgpu),
            "i915" => Some(GpuDriver::I915),
            "xe" => Some(GpuDriver::Xe),
            _ => None,
        }
    }
}
