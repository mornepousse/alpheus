//! Resources, read from /proc and /sys with no command at all, on the event
//! loop (a few µs per reading, every `[resources] interval` seconds): CPU use
//! since the previous reading (the aggregate `cpu` line only, so CPU hotplug
//! never confuses it), memory in use like htop (tenths of GiB, caches left
//! out, shared memory kept; see `parse_meminfo`), the chosen sensor's
//! temperature — the max across every match when several packages or
//! drivers share the hint's name, re-resolved by name whenever a cached
//! sensor file stops existing (hwmon numbers are not stable across a reboot
//! or a hot-(re)plug: never kept as a bare `hwmonN`), and the disks — each
//! `disk_mounts` path, else `$HOME` — by `statvfs` once every `disk_interval`
//! seconds, the last figures repeated in between (a `disk_mounts` path on a
//! network filesystem, found once at start in /proc/self/mountinfo, is never
//! read and shows —; a hung `$HOME` mount would still stall that call:
//! docs/decisions.md, "Disks are read every `disk_interval`
//! seconds, the last figures repeat between reads"), and the GPU's usage and
//! VRAM from its card's sysfs files (amdgpu's busy share, or Intel's estimate
//! from idle residency; the card picked by its driver link, `gpu_metric` deciding at start what is read; docs/decisions.md, "GPU
//! usage comes from sysfs only; NVIDIA proprietary shows —"). A file that
//! can't be read leaves its own figure out; the next tick tries again, the
//! next `disk_interval` for a disk (resources have no down state). `root` is
//! "/" in the daemon, a temporary tree in tests.
//!
//! Never:
//! - run a command: everything comes from `/proc` and `/sys`, which is why the resources module
//!   adds no process (`the_only_stream_is_pw_dump_monitor` pins the one child the daemon keeps,
//!   `the_tray_spawns_no_thread` lists this file);
//! - read what no item asks for: an item left out of `[resources] show` is never read, and
//!   `gpu_sensor` exists so that a discrete GPU's sensor is not woken on a hybrid laptop;
//! - wake a GPU or keep it from falling asleep: `device/power/runtime_status` is read before any
//!   usage file and a card that is not awake gives no figure (`only_an_active_card_is_read`); the
//!   usage file (and, in `both`, the hwmon under that same card) is read at most once per its
//!   autosuspend delay and a second (`usage_is_read_once_per_autosuspend_delay_and_a_second`);
//!   `auto` reads only the `boot_vga` card (docs/decisions.md, "A GPU's usage is read without
//!   keeping it awake");
//! - log a disk path, an interface or a card
//!   (`the_resources_reader_never_logs_a_mount_an_interface_or_a_card`);
//! - keep more than the ring: the last 60 samples, about 3.3 KB (`the_history_stays_small`).
//!
//! See: docs/features/resources.md (the items, the ring and the graphs), docs/configuration.md
//! (`[resources]`), docs/measurements.md (what a reading costs on the loop).

use crate::system::{GpuBusy, NetRate, Sample};
use alpheus_base::log::write as log;
use alpheus_base::sys::FsBlocks;
use alpheus_config::config::DISKS;
use alpheus_config::config::{GpuMetric, ResourceItem, ResourcesConfig};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod gpu;
mod net;
mod temp;

pub use gpu::*;
pub use net::*;
pub use temp::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

/// The aggregate line of /proc/stat: `cpu  user nice system idle iowait irq softirq steal …`.
pub fn parse_stat(line: &str) -> Option<CpuTimes> {
    let mut fields = line.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let v = fields.take(8).map(|x| x.parse::<u64>().ok()).collect::<Option<Vec<u64>>>()?;
    if v.len() < 5 {
        return None;
    }
    let total = v.iter().sum::<u64>();
    Some(CpuTimes { busy: total.saturating_sub(v[3] + v[4]), total })
}

/// CPU use between two readings, rounded; None if the counters didn't move forward.
pub fn cpu_percent(a: CpuTimes, b: CpuTimes) -> Option<u8> {
    let dt = b.total.checked_sub(a.total).filter(|d| *d > 0)?;
    let db = b.busy.checked_sub(a.busy)?;
    Some(((db * 100 + dt / 2) / dt).min(100) as u8)
}

/// KiB in a GiB.
const GIB_KB: u64 = 1024 * 1024;

/// Memory in use, in tenths of GiB, rounded (shown as "10.5G"). Like htop
/// (2026-10-06: RAM only, caches left out): MemTotal − MemFree −
/// Buffers − (Cached + SReclaimable − Shmem). Shmem (tmpfs, shared buffers)
/// sits inside Cached but cannot be reclaimed, so it stays counted as used;
/// SReclaimable or Shmem absent (old kernels) count as 0. Without Buffers or
/// Cached, MemTotal − MemAvailable, then MemTotal − MemFree (pre-3.14).
pub fn parse_meminfo(text: &str) -> Option<u16> {
    let field = |k: &str| field(text, k);
    let total = field("MemTotal:").filter(|t| *t > 0)?;
    let free_style = || {
        let reclaimable = (field("Cached:")? + field("SReclaimable:").unwrap_or(0)).saturating_sub(field("Shmem:").unwrap_or(0));
        Some(field("MemFree:")? + field("Buffers:")? + reclaimable)
    };
    let available = free_style().or_else(|| field("MemAvailable:")).or_else(|| field("MemFree:"))?;
    let used = total.saturating_sub(available);
    u16::try_from((used * 10 + GIB_KB / 2) / GIB_KB).ok()
}

/// The kB figure of a `/proc/meminfo` line.
fn field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(key)?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok())
}

/// Installed memory, in tenths of GiB, rounded.
pub fn parse_mem_total(text: &str) -> Option<u16> {
    let total = field(text, "MemTotal:").filter(|t| *t > 0)?;
    u16::try_from((total * 10 + GIB_KB / 2) / GIB_KB).ok()
}

/// While the sensor list is empty (nothing matched `hint` yet, or no sensor
/// at all), how many ticks to wait before scanning hwmon/thermal again:
/// re-running `pick_sensor` walks both directories and reads a `name`/`type`
/// file per entry, real work compared to the few `canonicalize` calls a
/// non-empty list costs every tick — cheap enough to afford once a tick, but
/// pointless to repeat that often for a sensor that may never appear (a
/// wrong `hint`, hardware without one).
const RETRY_EMPTY_EVERY_TICKS: u32 = 30;

/// `statvfs(3)`, injectable: tests never ask the real filesystem.
pub type StatFs = fn(&Path) -> Option<FsBlocks>;

/// Where the reader looks: `root` is "/" in the daemon and a temporary tree in tests, `home` the
/// directory whose filesystem the disk figure measures (None: no figure), `statfs` the call.
pub struct Roots {
    pub root: PathBuf,
    pub home: Option<PathBuf>,
    pub statfs: StatFs,
}

/// Which temperature a `Sensor` follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SensorKind {
    Cpu,
    Gpu,
}

/// One temperature, resolved by name and re-resolved when it goes stale (see `Sensor::read`).
struct Sensor {
    kind: SensorKind,
    hint: String,
    /// Each match, alongside the canonicalised `/sys/devices/...` path it
    /// resolved to at the time: hwmon numbers are not stable across a
    /// reboot or a hot-(re)plug, so a bare `hwmonN` can silently start
    /// naming a different device (freed, then reused by something else)
    /// without ever disappearing — `exists()` alone would miss that.
    sensors: Vec<(PathBuf, PathBuf)>,
    /// Ticks left before retrying a pick while `sensors` is empty;
    /// re-resolution driven by a stale path (see `still_resolves`) is not
    /// throttled.
    retry_in: u32,
    /// Whether "nothing matches" is worth a log line this time: once per
    /// such stretch, not once per tick.
    no_match_log: NoMatchLog,
}

pub struct Reader {
    roots: Roots,
    show: Vec<ResourceItem>,
    cpu_sensor: Option<Sensor>,
    gpu_sensor: Option<Sensor>,
    /// The card read for GPU usage, or whose cadence a named secondary card's hwmon keeps in `temp`;
    /// None when `gpu` is not shown or neither applies.
    gpu_usage: Option<GpuUsage>,
    previous: Option<CpuTimes>,
    /// `[resources] net_interface`; None (empty in the file): the default route's interface.
    net_interface: Option<String>,
    /// The interface of the last successful net reading, its counters and when.
    net: Option<(String, NetCounters, Instant)>,
    /// `[resources] disk_mounts`, or `$HOME` alone when the list is empty (nothing without either).
    disk_paths: Vec<PathBuf>,
    /// Which `disk_mounts` paths lie on a network filesystem, decided once at start: never read.
    disk_remote: [bool; DISKS],
    /// The last disk figures, copied into every sample until the next reading.
    disks: [Option<u8>; DISKS],
    /// When the disks were last read; None before the first pass that shows `disk`.
    disks_at: Option<Instant>,
    disk_interval: Duration,
}

/// Does `path` still canonicalise to the device `was` named when resolved?
/// False both when `path` is gone (reboot, hot-unplug) and when it now
/// points elsewhere (hwmon renumbering reusing that number for a different
/// device): either way, the cached path can no longer be trusted.
fn still_resolves(path: &Path, was: &Path) -> bool {
    std::fs::canonicalize(path).is_ok_and(|now| now == was)
}

/// Whether an empty sensor list is worth a log line: the first time, or the
/// first time again since a match was last found. Mirrors `DomainLog`'s
/// first-failure-only rate limiting (sources/dbus/mod.rs).
#[derive(Debug, Default)]
struct NoMatchLog(bool);

impl NoMatchLog {
    /// Records this resolution's result; `true` only the first time `empty`
    /// holds in a row.
    fn note(&mut self, empty: bool) -> bool {
        if !empty {
            self.0 = false;
            return false;
        }
        let first = !self.0;
        self.0 = true;
        first
    }
}

impl Sensor {
    fn new(kind: SensorKind, hint: &str, root: &Path) -> Sensor {
        let mut s = Sensor { kind, hint: hint.to_string(), sensors: Vec::new(), retry_in: 0, no_match_log: NoMatchLog::default() };
        s.resolve(root);
        s
    }

    /// Re-runs the pick and canonicalises every match; logs once if the
    /// result is empty, and arms the throttled empty-list retry.
    fn resolve(&mut self, root: &Path) {
        let picked = match self.kind {
            SensorKind::Cpu => pick_sensor(root, &self.hint),
            SensorKind::Gpu => pick_gpu(root, &self.hint),
        };
        self.sensors = picked.into_iter().filter_map(|p| std::fs::canonicalize(&p).ok().map(|c| (p, c))).collect();
        if self.sensors.is_empty() {
            self.retry_in = RETRY_EMPTY_EVERY_TICKS;
        }
        if self.no_match_log.note(self.sensors.is_empty()) {
            let what = match self.kind {
                SensorKind::Cpu => "temperature sensor",
                SensorKind::Gpu => "GPU sensor",
            };
            log(&format!("resources: no {what} matches {:?}", self.hint));
        }
    }

    /// The max reading across every match; re-resolves by name first when a
    /// cached path no longer resolves to the same device (hwmon is not
    /// stable across a reboot or a hot-(re)plug — never addressed as a bare
    /// `hwmonN`), or, throttled, when nothing has matched so far.
    fn read(&mut self, root: &Path) -> Option<i16> {
        if self.sensors.iter().any(|(p, was)| !still_resolves(p, was)) {
            self.resolve(root);
        } else if self.sensors.is_empty() {
            match self.retry_in.checked_sub(1) {
                Some(n) => self.retry_in = n,
                None => self.resolve(root),
            }
        }
        self.sensors.iter().filter_map(|(p, _)| read_temperature(p)).max()
    }
}

impl Reader {
    /// Resolves the sensors once, by name, at startup.
    pub fn new(roots: Roots, config: &ResourcesConfig) -> Reader {
        let show = config.show.clone();
        let sensor = |item, kind, hint: &str| show.contains(&item).then(|| Sensor::new(kind, hint, &roots.root));
        let cpu_sensor = sensor(ResourceItem::Temperature, SensorKind::Cpu, &config.sensor);
        // What `gpu` reads is decided once, here: `auto` reads usage when a card offering it is
        // there at start, else the temperature, never both.
        let hint = &config.gpu_sensor;
        let (gpu_sensor, gpu_usage) = match (show.contains(&ResourceItem::Gpu), config.gpu_metric) {
            (false, _) => (None, None),
            // A named secondary card's hwmon keeps the usage read's cadence: it marks the card busy too.
            // So does a named card absent at start (an eGPU plugged in later), picked when it comes.
            (true, GpuMetric::Temp) => {
                let card = pick_card(&roots.root, hint);
                let gated = GpuDriver::from_name(hint).is_some() && card.as_ref().is_none_or(|c| !boot_vga(c));
                (sensor(ResourceItem::Gpu, SensorKind::Gpu, hint), gated.then(|| GpuUsage::new(hint, card, false, false)))
            }
            (true, GpuMetric::Usage) => (None, Some(GpuUsage::new(hint, pick_card(&roots.root, hint), true, false))),
            // The sensor by name only while there is no card: with one, its own hwmon.
            (true, GpuMetric::Both) => {
                (sensor(ResourceItem::Gpu, SensorKind::Gpu, hint), Some(GpuUsage::new(hint, pick_card(&roots.root, hint), true, true)))
            }
            (true, GpuMetric::Auto) => match pick_card(&roots.root, hint) {
                Some(card) => (None, Some(GpuUsage::new(hint, Some(card), true, false))),
                None => (sensor(ResourceItem::Gpu, SensorKind::Gpu, hint), None),
            },
        };
        let net_interface = Some(config.net_interface.clone()).filter(|n| !n.is_empty());
        // Kept only when `disk` is shown: an item left out keeps no state.
        let disk_paths = match show.contains(&ResourceItem::Disk) {
            false => Vec::new(),
            true if config.disk_mounts.is_empty() => roots.home.iter().cloned().collect(),
            true => config.disk_mounts.iter().take(DISKS).cloned().collect(),
        };
        let mut disk_remote = [false; DISKS];
        if show.contains(&ResourceItem::Disk) && !config.disk_mounts.is_empty() {
            let mountinfo = std::fs::read_to_string(roots.root.join("proc/self/mountinfo")).unwrap_or_default();
            for (remote, path) in disk_remote.iter_mut().zip(&disk_paths) {
                *remote = on_network_fs(&mountinfo, path);
            }
        }
        Reader {
            roots,
            show,
            cpu_sensor,
            gpu_sensor,
            gpu_usage,
            previous: None,
            net_interface,
            net: None,
            disk_paths,
            disk_remote,
            disks: [None; DISKS],
            disks_at: None,
            disk_interval: Duration::from_secs(config.disk_interval),
        }
    }

    /// Follows a new `[resources]` (the control center's change of `show` or `disk_mounts`): what
    /// `new` resolves is resolved again, the GPU card, the sensors and the mounts' filesystem
    /// types, and the figures start cold. The roots stay.
    pub fn reconfigure(&mut self, config: &ResourcesConfig) {
        let roots = Roots { root: self.roots.root.clone(), home: self.roots.home.clone(), statfs: self.roots.statfs };
        *self = Reader::new(roots, config);
    }

    /// Whether the disks are read on this pass: the first one, then once `disk_interval` has passed
    /// since the last reading.
    fn disk_due(&self, now: Instant) -> bool {
        self.disks_at.is_none_or(|at| now.saturating_duration_since(at) >= self.disk_interval)
    }

    fn shows(&self, item: ResourceItem) -> bool {
        self.show.contains(&item)
    }

    /// The first temperature match, diagnostics only: `sample` reads every match and keeps the max.
    pub fn sensor(&self) -> Option<&Path> {
        self.cpu_sensor.as_ref()?.sensors.first().map(|(p, _)| p.as_path())
    }

    /// Net throughput of the named interface, or else of the default route's, against the last
    /// reading of that same interface; the new counters replace the old ones on every successful
    /// read. A named interface never reads /proc/net/route.
    fn net(&mut self, now: Instant) -> Option<NetRate> {
        // A named interface is borrowed: no allocation per tick; only a change of interface (or the
        // first reading) stores an owned name.
        let routed;
        let iface: &str = match &self.net_interface {
            Some(name) => name,
            None => {
                routed = std::fs::read_to_string(self.roots.root.join("proc/net/route")).ok().and_then(|t| default_route(&t));
                match &routed {
                    Some(name) => name,
                    None => {
                        self.net = None;
                        return None;
                    }
                }
            }
        };
        let counters = std::fs::read_to_string(self.roots.root.join("proc/net/dev")).ok().and_then(|t| net_counters(&t, iface));
        let Some(counters) = counters else {
            self.net = None;
            return None;
        };
        match &mut self.net {
            Some((was, prev, at)) if was == iface => {
                let rate = net_rate(*prev, counters, now.saturating_duration_since(*at));
                (*prev, *at) = (counters, now);
                rate
            }
            slot => {
                *slot = Some((iface.to_owned(), counters, now));
                None
            }
        }
    }

    /// One reading at the current time.
    pub fn sample(&mut self) -> Sample {
        self.sample_at(Instant::now())
    }

    /// One reading; each figure only when its item is in `show` (the others stay None, nothing read).
    pub(crate) fn sample_at(&mut self, now: Instant) -> Sample {
        let mut sample = Sample::default();
        if self.shows(ResourceItem::Cpu) {
            let now = first_line(&self.roots.root.join("proc/stat")).and_then(|l| parse_stat(&l));
            sample.cpu = match (self.previous, now) {
                (Some(a), Some(b)) => cpu_percent(a, b),
                _ => None,
            };
            self.previous = now;
        }
        if self.shows(ResourceItem::Memory)
            && let Ok(text) = std::fs::read_to_string(self.roots.root.join("proc/meminfo"))
        {
            sample.memory = parse_meminfo(&text);
            sample.memory_total = parse_mem_total(&text);
        }
        if self.shows(ResourceItem::Temperature) {
            sample.temperature = self.cpu_sensor.as_mut().and_then(|s| s.read(&self.roots.root));
        }
        if self.shows(ResourceItem::Disk) {
            if self.disk_due(now) {
                // A failing call leaves that figure out until the next reading. `statvfs` runs on
                // the loop, so a listed path on a network filesystem is never asked (a hung server
                // would stall it); `$HOME` is, whatever it lies on.
                for ((slot, path), remote) in self.disks.iter_mut().zip(&self.disk_paths).zip(self.disk_remote) {
                    *slot = if remote { None } else { (self.roots.statfs)(path).and_then(disk_percent) };
                }
                self.disks_at = Some(now);
            }
            sample.disks = self.disks;
        }
        if self.shows(ResourceItem::Net) {
            sample.net = self.net(now);
        }
        if self.shows(ResourceItem::Gpu) {
            let root = &self.roots.root;
            let mut sensor = || self.gpu_sensor.as_mut().and_then(|s| s.read(root));
            match self.gpu_usage.as_mut() {
                None => sample.gpu = sensor(),
                Some(usage) => {
                    // The hwmon read (`both`, or `temp` with a named secondary card) follows the
                    // usage read: a card's sensor marks it busy as its usage file does.
                    sample.gpu = match usage.read(root, now) {
                        UsagePass::NoCard => sensor(),
                        UsagePass::Read => {
                            usage.temperature = match (usage.card_temp, &usage.card) {
                                (true, Some(card)) => card_temperature(card),
                                _ => sensor(),
                            };
                            usage.temperature
                        }
                        UsagePass::Repeat => usage.temperature,
                        UsagePass::Asleep => None,
                    };
                    (sample.gpu_busy, sample.vram) = usage.last;
                }
            }
        }
        sample
    }
}

#[cfg(test)]
mod tests;
