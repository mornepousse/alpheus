//! `[resources]`, `[battery]`, `[media]`, `[privacy]` and `[failed]`.

use super::*;

/// Longest `[resources] disk_interval`, in seconds (five minutes).
pub const DISK_INTERVAL_MAX: u64 = 300;

/// Longest interface name the kernel accepts (`IFNAMSIZ` 16, less the final NUL).
pub const NET_INTERFACE_MAX: usize = 15;

/// One figure of the resources module, in the order `[resources] show` lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceItem {
    Cpu,
    Memory,
    Temperature,
    Net,
    Disk,
    Gpu,
}

impl ResourceItem {
    /// The word `bar.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            ResourceItem::Cpu => "cpu",
            ResourceItem::Memory => "memory",
            ResourceItem::Temperature => "temperature",
            ResourceItem::Net => "net",
            ResourceItem::Disk => "disk",
            ResourceItem::Gpu => "gpu",
        }
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResourcesConfig {
    /// Seconds between two readings of /proc (1 to 60).
    pub interval: u64,
    /// Retired and ignored (the CPU sparkline is gone): read so an existing `bar.toml` still loads,
    /// with one warning (`retired::RESOURCES_GRAPH`). None when the file does not set it.
    pub graph: Option<u16>,
    /// Temperature sensor: an hwmon `name` (coretemp, k10temp…) or a thermal
    /// zone `type` (x86_pkg_temp…); empty = automatic.
    pub sensor: String,
    /// The figures shown, in this order (never empty, no repeat).
    pub show: Vec<ResourceItem>,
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
            graph: None,
            sensor: String::new(),
            show: vec![ResourceItem::Cpu, ResourceItem::Memory, ResourceItem::Temperature],
            gpu_sensor: String::new(),
            gpu_metric: GpuMetric::Auto,
            net_interface: String::new(),
            disk_mounts: Vec::new(),
            disk_interval: 15,
        }
    }
}

/// How a battery segment shows up (reason not recorded): every peripheral
/// with a real percentage defaults to "always" (today's behaviour); one that
/// only reports a coarse UPower `BatteryLevel` defaults to "low" (today's
/// behaviour: hidden unless Low, Critical or Action).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BatteryVisibility {
    Always,
    Low,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BatteryConfig {
    /// Peripherals with a real percentage: shown always by default, warn below 20 % and error
    /// below 10 %, as the laptop's own battery (`segments::charge_state`).
    pub peripherals: BatteryVisibility,
    /// Peripherals that only report a coarse level: "always" shows the bare
    /// icon (error tint when low, normal otherwise), "low" (default) shows
    /// it only when Low, Critical or Action, "never" hides it.
    pub coarse: BatteryVisibility,
    /// Percentages at which the discharging laptop battery notifies (sorted descending and
    /// de-duplicated at load, 1 to 99); the lowest is critical; empty turns it off.
    pub warn: Vec<u8>,
    /// UPower's charge limit: unset, never touched; `true`, turned on at start (and the quick
    /// panel's one-shot full charge); `false`, turned off. Needs the `battery` module.
    pub charge_limit: Option<bool>,
}

impl Default for BatteryConfig {
    fn default() -> Self {
        BatteryConfig { peripherals: BatteryVisibility::Always, coarse: BatteryVisibility::Low, warn: vec![20, 10, 5], charge_limit: None }
    }
}

/// The narrowest and widest `[media] title_max`, in cells.
pub const TITLE_MAX_MIN: u16 = 8;
pub const TITLE_MAX_MAX: u16 = 80;

/// `[media]`: the title's width in the bar, and the players never shown.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaConfig {
    /// Cells of the title in the bar (8 to 80), "…" included.
    pub title_max: u16,
    /// Substrings of a player's bus name: that player is never queried. playerctld is always
    /// ignored, whatever this holds.
    pub ignore: Vec<String>,
}

impl Default for MediaConfig {
    fn default() -> Self {
        MediaConfig { title_max: 30, ignore: vec!["kdeconnect".into()] }
    }
}

/// `[privacy]`: the apps never shown (`ignore`) and, for the camera scan, where
/// devices and processes are listed (`dev_dir`, `proc_dir`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrivacyConfig {
    /// App names left out of the indicators, compared whole and case-insensitively.
    pub ignore: Vec<String>,
    /// Where video devices are listed (watched, never opened).
    pub dev_dir: PathBuf,
    /// Where processes are listed (their `comm` and open files are read).
    pub proc_dir: PathBuf,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        PrivacyConfig { ignore: Vec::new(), dev_dir: PathBuf::from("/dev"), proc_dir: PathBuf::from("/proc") }
    }
}

/// `[failed]`: how the failed-units count is followed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FailedConfig {
    /// Also count the user manager's failed units (the session bus).
    pub user_units: bool,
    /// `Subscribe()` to systemd so that a change arrives at once (the icon is instant, and systemd
    /// and dbus-daemon send a signal per unit change to every subscriber; the default); false: the
    /// count is read on triggers only (a resume, `failed-refresh`, another domain's wake-up, a
    /// piggyback). See docs/decisions.md, "The failed-units count is pushed by a subscription, and
    /// read on triggers when it is off".
    pub subscribe: bool,
    /// A notification when the count rises.
    pub notify: bool,
}

impl Default for FailedConfig {
    fn default() -> Self {
        FailedConfig { user_units: true, subscribe: true, notify: false }
    }
}
