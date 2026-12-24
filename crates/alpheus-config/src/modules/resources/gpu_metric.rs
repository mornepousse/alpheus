//! `GpuMetric`, what the GPU figure measures.

use serde::Deserialize;

/// What the `gpu` item shows: its usage (and VRAM in the popup), its temperature, or both. Decided
/// once at start; only what it names is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuMetric {
    /// Usage when a card offering it is found at start, else the temperature.
    #[default]
    Auto,
    Usage,
    Temp,
    Both,
}
