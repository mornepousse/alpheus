//! `Sample`, one reading of /proc and /sys.

use crate::resources::gpu_busy::GpuBusy;
use crate::resources::net_rate::NetRate;
use alpheus_config::modules::resources::DISKS;

/// One reading of /proc and /sys. `cpu: None` on the first one (it takes two).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sample {
    /// Percent, since the previous reading.
    pub cpu: Option<u8>,
    /// Memory in use like htop (caches left out, shared memory kept; see
    /// `sources::resources::parse_meminfo`), in tenths of GiB: 61 = 6.1G.
    pub memory: Option<u16>,
    /// °C.
    pub temperature: Option<i16>,
    /// Throughput of the default route's interface; None until two readings or without a route.
    pub net: Option<NetRate>,
    /// Percent in use, like `df`, of each `[resources] disk_mounts` path in order (`$HOME`'s
    /// filesystem first when the list is empty); the slots past the list stay None.
    pub disks: [Option<u8>; DISKS],
    /// GPU temperature, °C.
    pub gpu: Option<i16>,
    /// GPU usage; None while the card is runtime-suspended, or without a card that offers it.
    pub gpu_busy: Option<GpuBusy>,
    /// VRAM in use, percent rounded up (amdgpu).
    pub vram: Option<u8>,
    /// Installed memory, in tenths of GiB (read with `memory`, never alone).
    pub memory_total: Option<u16>,
}
