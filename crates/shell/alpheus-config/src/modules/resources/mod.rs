//! `[resources]`, `[media]`, `[privacy]` and `[failed]`.

pub mod display;
pub mod gpu_metric;
pub mod resource_item;

use crate::modules::resources::display::ResourceDisplay;
use crate::modules::resources::gpu_metric::GpuMetric;
use crate::modules::resources::resource_item::ResourceItem;
use serde::Deserialize;
use std::path::PathBuf;

/// Paths the disk item can follow (`[resources] disk_mounts` holds at most this many).
pub const DISKS: usize = 4;

/// Longest `[resources] disk_interval`, in seconds (five minutes).
pub const DISK_INTERVAL_MAX: u64 = 300;

/// Longest interface name the kernel accepts (`IFNAMSIZ` 16, less the final NUL).
pub const NET_INTERFACE_MAX: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResourcesConfig {
    /// Seconds between two readings of /proc (1 to 60).
    pub interval: u64,
    /// Temperature sensor: an hwmon `name` (coretemp, k10temp…) or a thermal
    /// zone `type` (x86_pkg_temp…); empty = automatic.
    pub sensor: String,
    /// The figures shown, in this order (never empty, no repeat).
    pub show: Vec<ResourceItem>,
    /// How the items appear in the bar: `text` (default), `bars` (3 px micro-gauges) or `auto`
    /// (micro-gauges at rest, figure beside any item in alert).
    pub display: ResourceDisplay,
    /// GPU hwmon `name` (amdgpu, nouveau, i915, xe, nvidia), and the driver of the card read for
    /// usage (amdgpu, i915, xe); empty = automatic (for usage, the `boot_vga` card only).
    pub gpu_sensor: String,
    /// What `gpu` shows: usage, temperature, or both (`auto`: usage when a card offers it).
    pub gpu_metric: GpuMetric,
    /// The interface whose throughput `net` shows; empty = the IPv4 default route's.
    pub net_interface: String,
    /// The paths whose filesystems `disk` measures, in order (at most `DISKS`, absolute, no
    /// repeat); empty = `$HOME`'s.
    pub disk_mounts: Vec<PathBuf>,
    /// Seconds between two readings of the disks (1 to 300): the first pass reads them, the
    /// passes in between repeat the last figures.
    pub disk_interval: u64,
}

impl Default for ResourcesConfig {
    fn default() -> Self {
        ResourcesConfig {
            interval: 2,
            sensor: String::new(),
            show: vec![ResourceItem::Cpu, ResourceItem::Memory, ResourceItem::Temperature],
            display: ResourceDisplay::default(),
            gpu_sensor: String::new(),
            gpu_metric: GpuMetric::Auto,
            net_interface: String::new(),
            disk_mounts: Vec::new(),
            disk_interval: 15,
        }
    }
}

pub(crate) fn check_resources(r: &ResourcesConfig) -> Result<(), String> {
    if !(1..=60).contains(&r.interval) {
        return Err(format!("resources.interval {} out of range 1 to 60 s", r.interval));
    }
    if r.show.is_empty() {
        return Err("resources.show empty (remove \"resources\" from modules instead; or list at least one of cpu, memory, temperature, net, disk, gpu)".into());
    }
    for (i, item) in r.show.iter().enumerate() {
        if r.show[..i].contains(item) {
            return Err(format!("resources.show: duplicate {:?}", item.name()));
        }
    }
    let n = &r.net_interface;
    if n.len() > NET_INTERFACE_MAX || n.contains(['/', ':']) || n.chars().any(char::is_whitespace) {
        return Err("resources.net_interface: not an interface name (at most 15 bytes, no '/', ':' or space)".into());
    }
    // The paths stay out of the messages: a mount's name can be private (docs/decisions.md).
    let mounts = &r.disk_mounts;
    if mounts.len() > DISKS {
        return Err(format!("resources.disk_mounts: {} entries, at most {DISKS}", mounts.len()));
    }
    for (i, path) in mounts.iter().enumerate() {
        if !path.is_absolute() {
            return Err(format!("resources.disk_mounts: entry {} is not an absolute path", i + 1));
        }
        // Never resolved (resolving could hang on a network mount), so a `..` would match the
        // path against the wrong mount point.
        if path.components().any(|c| c == std::path::Component::ParentDir) {
            return Err(format!("resources.disk_mounts: entry {} holds a '..' component", i + 1));
        }
        if mounts[..i].contains(path) {
            return Err(format!("resources.disk_mounts: entry {} repeats an earlier one", i + 1));
        }
    }
    if !(1..=DISK_INTERVAL_MAX).contains(&r.disk_interval) {
        return Err(format!("resources.disk_interval {} out of range 1 to {DISK_INTERVAL_MAX} s", r.disk_interval));
    }
    Ok(())
}
