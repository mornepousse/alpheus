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

use crate::config::{GpuMetric, ResourceItem, ResourcesConfig};
use crate::log::write as log;
use crate::sys::FsBlocks;
use crate::system::{DISKS, GpuBusy, NetRate, Sample};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

fn first_line(path: &Path) -> Option<String> {
    let mut line = String::new();
    BufReader::new(File::open(path).ok()?).read_line(&mut line).ok()?;
    Some(line.trim().to_string())
}

/// A sysfs temperature (millidegrees) in °C, rounded.
pub fn read_temperature(path: &Path) -> Option<i16> {
    let milli: i64 = first_line(path)?.parse().ok()?;
    i16::try_from((milli as f64 / 1000.0).round() as i64).ok()
}

/// hwmon drivers of a CPU, by preference: Intel's package, AMD's Tdie/Tctl…
const HWMON: [&str; 4] = ["coretemp", "k10temp", "zenpower", "cpu_thermal"];
/// Thermal zones of a CPU, by preference.
const ZONES: [&str; 5] = ["x86_pkg_temp", "TCPU", "cpu-thermal", "cpu_thermal", "acpitz"];

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Within one hwmon directory, the file to read: the input labelled `Tdie`
/// when present (AMD, modern `k10temp`), else the one labelled `Tctl` (AMD,
/// `temp1_input` without a `Tdie`: offset and hotter than the die), else
/// `temp1_input` (Intel's `coretemp` package, and every driver with no
/// Tdie/Tctl distinction).
fn hwmon_temp(dir: &Path) -> PathBuf {
    let labelled = |label: &str| {
        entries(dir).into_iter().find_map(|p| {
            let stem = p.file_name()?.to_str()?.strip_suffix("_label")?.to_string();
            (first_line(&p)? == label).then(|| dir.join(format!("{stem}_input")))
        })
    };
    labelled("Tdie").or_else(|| labelled("Tctl")).unwrap_or_else(|| dir.join("temp1_input"))
}

/// Every hwmon directory with a temperature file: its driver name and that file.
fn hwmon_list(root: &Path) -> Vec<(String, PathBuf)> {
    entries(&root.join("sys/class/hwmon"))
        .into_iter()
        .filter_map(|d| Some((first_line(&d.join("name"))?, hwmon_temp(&d))))
        .filter(|(_, p)| p.exists())
        .collect()
}

/// hwmon drivers of a GPU, by preference.
const GPU_HWMON: [&str; 5] = ["amdgpu", "nouveau", "i915", "xe", "nvidia"];

/// Every hwmon temperature file of the GPU named `hint`, or, empty, of the first driver of
/// `GPU_HWMON` found. Never a thermal zone (none names a GPU reliably); several matches when
/// several cards share a driver, the caller takes the max.
pub fn pick_gpu(root: &Path, hint: &str) -> Vec<PathBuf> {
    let hwmon = hwmon_list(root);
    let find_all = |name: &str| -> Vec<PathBuf> { hwmon.iter().filter(|(n, _)| n == name).map(|(_, p)| p.clone()).collect() };
    if !hint.is_empty() {
        return find_all(hint);
    }
    GPU_HWMON.iter().map(|n| find_all(n)).find(|v| !v.is_empty()).unwrap_or_default()
}

/// Every hwmon or thermal-zone file matching `hint` (or, empty, the first
/// name found by preference) — several when more than one package or driver
/// shares that name; the caller takes the max.
pub fn pick_sensor(root: &Path, hint: &str) -> Vec<PathBuf> {
    let hwmon = hwmon_list(root);
    let zones: Vec<(String, PathBuf)> = entries(&root.join("sys/class/thermal"))
        .into_iter()
        .filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("thermal_zone")))
        .filter_map(|d| Some((first_line(&d.join("type"))?, d.join("temp"))))
        .collect();
    let find_all = |list: &[(String, PathBuf)], name: &str| -> Vec<PathBuf> {
        list.iter().filter(|(n, _)| n == name).map(|(_, p)| p.clone()).collect()
    };
    if !hint.is_empty() {
        let hw = find_all(&hwmon, hint);
        return if !hw.is_empty() { hw } else { find_all(&zones, hint) };
    }
    for n in HWMON {
        let hw = find_all(&hwmon, n);
        if !hw.is_empty() {
            return hw;
        }
    }
    for n in ZONES {
        let z = find_all(&zones, n);
        if !z.is_empty() {
            return z;
        }
    }
    Vec::new()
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetCounters {
    pub rx: u64,
    pub tx: u64,
}

/// The interface of the IPv4 default route in /proc/net/route text: among the lines that are up
/// (flag 1) with a zero destination and mask, the lowest metric (the first on a tie).
pub fn default_route(route: &str) -> Option<String> {
    route
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (iface, dest, _gateway, flags) = (f.next()?, f.next()?, f.next()?, f.next()?);
            let metric = f.nth(2)?.parse::<u32>().ok()?;
            let mask = f.next()?;
            let up = u32::from_str_radix(flags, 16).ok()? & 1 != 0;
            (up && dest == "00000000" && mask == "00000000").then_some((metric, iface))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, iface)| iface.to_string())
}

/// Bytes received and sent by `iface` in /proc/net/dev text (the exact name, not a prefix).
pub fn net_counters(dev: &str, iface: &str) -> Option<NetCounters> {
    let line = dev.lines().find_map(|l| l.trim_start().strip_prefix(iface)?.strip_prefix(':'))?;
    let mut f = line.split_whitespace();
    let rx = f.next()?.parse().ok()?;
    let tx = f.nth(7)?.parse().ok()?;
    Some(NetCounters { rx, tx })
}

/// Bytes per second between two readings; None for counters that went back (an interface reset)
/// or no time elapsed.
pub fn net_rate(prev: NetCounters, now: NetCounters, elapsed: Duration) -> Option<NetRate> {
    let ms = Some(elapsed.as_millis()).filter(|m| *m > 0)?;
    let per_s = |a: u64, b: u64| Some(u64::try_from(u128::from(b.checked_sub(a)?) * 1000 / ms).unwrap_or(u64::MAX));
    Some(NetRate { down: per_s(prev.rx, now.rx)?, up: per_s(prev.tx, now.tx)? })
}

/// Disk in use like `df`: used / (used + available), rounded up, so a nearly full disk never reads
/// lower than `df`'s. None for a filesystem with no blocks. Computed in u128: no overflow.
pub fn disk_percent(fs: FsBlocks) -> Option<u8> {
    let used = u128::from(fs.blocks.saturating_sub(fs.free));
    let denom = used + u128::from(fs.avail);
    if fs.blocks == 0 || denom == 0 {
        return None;
    }
    Some(((used * 100).div_ceil(denom)).min(100) as u8)
}

/// Filesystem types a `statvfs` could block on: served over the network, or an automount point
/// (`autofs`), which a `statvfs` would mount there and then (a NAS share, on the loop). A
/// `disk_mounts` path on one is never `statvfs`-ed, so a server that stops answering can never
/// block the loop (docs/decisions.md, "Disks are read every `disk_interval` seconds, the last
/// figures repeat between reads"). A local automount (systemd's `/boot`) shows — as well.
const NETWORK_FS: [&str; 14] =
    ["nfs", "nfs4", "cifs", "smb3", "smbfs", "sshfs", "9p", "ceph", "glusterfs", "davfs", "afs", "lustre", "autofs", "fuse"];

/// FUSE filesystems known to be local: every other `fuse.*` type (sshfs, rclone, gvfs…) counts as
/// remote, as an unknown one could be served over the network.
const LOCAL_FUSE: [&str; 3] = ["fuse.gocryptfs", "fuse.cryfs", "fuse.encfs"];

/// Whether a `statvfs` on a filesystem of type `fstype` (mountinfo's field after ` - `) could block.
fn remote_fs(fstype: &str) -> bool {
    NETWORK_FS.contains(&fstype) || (fstype.starts_with("fuse.") && !LOCAL_FUSE.contains(&fstype))
}

/// A mount point of `/proc/self/mountinfo`, its `\NNN` octal escapes (a space is `\040`) undone.
fn unescape(field: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let b = field.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let octal = b.get(i + 1..i + 4).filter(|d| b[i] == b'\\' && d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match octal {
            Some(d) => {
                out.push(d.iter().fold(0u8, |n, c| n.wrapping_mul(8).wrapping_add(c - b'0')));
                i += 4;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    PathBuf::from(std::ffi::OsString::from_vec(out))
}

/// Whether `path` lies on a network filesystem, per `mountinfo` (the text of /proc/self/mountinfo):
/// the mount with the longest mount point containing `path`, the later line on a tie (a mount over
/// another). Matched by components, with no access to `path` itself (resolving it could hang on
/// the very mount it is about): a symlink to a network mount is not followed.
pub fn on_network_fs(mountinfo: &str, path: &Path) -> bool {
    let mut best: Option<(usize, bool)> = None;
    for line in mountinfo.lines() {
        let mut fields = line.split(' ');
        let Some(point) = fields.nth(4).map(unescape) else { continue };
        let Some(fstype) = line.split_once(" - ").and_then(|(_, rest)| rest.split(' ').next()) else { continue };
        let depth = point.components().count();
        if path.starts_with(&point) && best.is_none_or(|(d, _)| depth >= d) {
            best = Some((depth, remote_fs(fstype)));
        }
    }
    best.is_some_and(|(_, remote)| remote)
}

/// The drivers whose cards offer a usage figure without root, in the order the automatic pick
/// prefers them; every other driver (evdi's monitor-only cards, NVIDIA's proprietary one) never wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuDriver {
    Amdgpu,
    I915,
    Xe,
}

impl GpuDriver {
    const PREFERENCE: [GpuDriver; 3] = [GpuDriver::Amdgpu, GpuDriver::I915, GpuDriver::Xe];

    fn from_name(name: &str) -> Option<GpuDriver> {
        match name {
            "amdgpu" => Some(GpuDriver::Amdgpu),
            "i915" => Some(GpuDriver::I915),
            "xe" => Some(GpuDriver::Xe),
            _ => None,
        }
    }
}

/// A GPU read for usage: `dir` is its `sys/class/drm/card<N>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub dir: PathBuf,
    pub driver: GpuDriver,
}

/// The card to read for usage among `sys/class/drm/card<N>` (connectors such as `card0-DP-1` are
/// not cards), its driver from the `device/driver` link's file name: with `hint`, the first card of
/// that driver only; else the first of `GpuDriver::PREFERENCE` found among the cards whose
/// `device/boot_vga` reads 1 — the one driving the panel, so a hybrid laptop's discrete GPU is never
/// read unless named (docs/decisions.md, "A GPU's usage is read without keeping it awake"). Reads
/// links and PCI attributes only: no file of the GPU itself is opened, so a suspended card stays
/// asleep.
pub fn pick_card(root: &Path, hint: &str) -> Option<Card> {
    let cards: Vec<Card> = entries(&root.join("sys/class/drm"))
        .into_iter()
        .filter(|d| {
            d.file_name()
                .and_then(|n| n.to_str()?.strip_prefix("card"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter_map(|dir| {
            let link = std::fs::read_link(dir.join("device/driver")).ok()?;
            let driver = GpuDriver::from_name(link.file_name()?.to_str()?)?;
            Some(Card { dir, driver })
        })
        .collect();
    let (wanted, boot_only) = match hint {
        "" => (GpuDriver::PREFERENCE.to_vec(), true),
        name => (vec![GpuDriver::from_name(name)?], false),
    };
    let boot = |c: &Card| !boot_only || boot_vga(c);
    wanted.into_iter().find_map(|driver| cards.iter().find(|c| c.driver == driver && boot(c)).cloned())
}

/// Whether the card is awake for runtime power management: `active`, `unsupported`, or no
/// `runtime_status` at all. Any other state (`suspended`, `suspending`, `resuming`) means its usage
/// files are not opened: reading them would wake it or hold it up.
pub fn runtime_active(card: &Card) -> bool {
    first_line(&card.dir.join("device/power/runtime_status")).is_none_or(|s| s == "active" || s == "unsupported")
}

/// An amdgpu card's busy percent and VRAM in use (percent, rounded up); each None when its file
/// can't be read.
pub fn read_amdgpu(card: &Card) -> (Option<u8>, Option<u8>) {
    let device = card.dir.join("device");
    let number = |file: &str| first_line(&device.join(file))?.parse::<u64>().ok();
    let busy = number("gpu_busy_percent").map(|p| p.min(100) as u8);
    let vram = match (number("mem_info_vram_used"), number("mem_info_vram_total")) {
        (Some(used), Some(total)) if total > 0 => Some((u128::from(used) * 100).div_ceil(u128::from(total)).min(100) as u8),
        _ => None,
    };
    (busy, vram)
}

/// An Intel card's idle residency, ms (a counter since boot): i915's RC6 residency, from
/// `gt/gt0/` (kernels with per-GT files), else from `power/` (older ones); xe's GT idle residency
/// under its PCI device's `tile0/gt0/gtidle/`. None for amdgpu, or when the file can't be read.
pub fn idle_ms(card: &Card) -> Option<u64> {
    let number = |file: &str| first_line(&card.dir.join(file))?.parse::<u64>().ok();
    match card.driver {
        GpuDriver::I915 => number("gt/gt0/rc6_residency_ms").or_else(|| number("power/rc6_residency_ms")),
        GpuDriver::Xe => number("device/tile0/gt0/gtidle/idle_residency_ms"),
        GpuDriver::Amdgpu => None,
    }
}

/// The share of the time between two idle readings the GPU was not idle, percent: 100 minus the
/// idle share, rounded, clamped to 0..=100. None when no time elapsed or the counter went back (a
/// wrap, or a reset). An estimate (docs/decisions.md, "Intel GPU usage is an idle-residency
/// estimate, labelled active"): a GPU out of its idle state is not necessarily loaded.
pub fn busy_from_idle(prev: (u64, Instant), now: (u64, Instant)) -> Option<u8> {
    let idle = u128::from(now.0.checked_sub(prev.0)?);
    let elapsed = now.1.checked_duration_since(prev.1)?.as_millis();
    if elapsed == 0 {
        return None;
    }
    let idle_share = (idle * 100 + elapsed / 2) / elapsed;
    Some(100u128.saturating_sub(idle_share) as u8)
}

/// The hottest hwmon temperature under the card's own device (`device/hwmon/hwmon<N>`), so that
/// `both` reads the very card whose `runtime_status` gates it, never another card of that driver.
fn card_temperature(card: &Card) -> Option<i16> {
    entries(&card.dir.join("device/hwmon")).iter().filter_map(|d| read_temperature(&hwmon_temp(d))).max()
}

/// Whether the card drives the panel (`device/boot_vga` reads 1).
fn boot_vga(card: &Card) -> bool {
    first_line(&card.dir.join("device/boot_vga")).is_some_and(|b| b == "1")
}

/// The shortest time between two reads of a card's usage or hwmon: its autosuspend delay and a
/// second, so that the card can still fall asleep between them (each read marks it busy). None
/// (every pass) without autosuspend: no readable file, or a negative delay (runtime PM off).
fn spacing(card: &Card) -> Option<Duration> {
    let ms: i64 = first_line(&card.dir.join("device/power/autosuspend_delay_ms"))?.parse().ok()?;
    u64::try_from(ms).ok().map(|ms| Duration::from_millis(ms) + Duration::from_secs(1))
}

/// What a pass of `GpuUsage::read` did, which the hwmon read of `both` follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UsagePass {
    /// No card: nothing to keep asleep.
    NoCard,
    /// The card is not awake: nothing read, nothing shown.
    Asleep,
    /// Too soon after the last read: the last figures repeat.
    Repeat,
    /// The usage files were read.
    Read,
}

/// The card read for usage (or, in `temp`, only kept for the cadence of a named secondary card's
/// hwmon), picked again (throttled) once its directory is gone; read at most once per `spacing`,
/// never while it is not awake (docs/decisions.md, "A GPU's usage is read without keeping it awake").
struct GpuUsage {
    hint: String,
    card: Option<Card>,
    /// False in `temp`: the gate only, no usage file opened.
    reads_usage: bool,
    /// True in `both`: the temperature is the card's own hwmon (`card_temperature`), not the
    /// sensor picked by name.
    card_temp: bool,
    /// Read when the card is picked and again each time it wakes: a delay changed while it slept
    /// (powertop, a udev rule) is followed from then on.
    spacing: Option<Duration>,
    /// Whether the last pass found the card not awake.
    asleep: bool,
    /// When the usage files were last read; None until then and after the card slept.
    read_at: Option<Instant>,
    /// The figures of the last read, repeated between throttled reads.
    last: (Option<GpuBusy>, Option<u8>),
    /// The hwmon temperature of the last read (`both`, or `temp`'s gate), repeated likewise.
    temperature: Option<i16>,
    /// The previous idle reading of an Intel card and when, the estimate's baseline; dropped when the
    /// card sleeps, so no difference spans a suspension.
    idle: Option<(u64, Instant)>,
    /// Ticks left before picking again while there is no card.
    retry_in: u32,
}

impl GpuUsage {
    fn new(hint: &str, card: Option<Card>, reads_usage: bool, card_temp: bool) -> GpuUsage {
        let mut usage = GpuUsage {
            hint: hint.to_string(),
            card: None,
            reads_usage,
            card_temp,
            spacing: None,
            asleep: false,
            read_at: None,
            last: (None, None),
            temperature: None,
            idle: None,
            retry_in: 0,
        };
        usage.set(card);
        usage
    }

    fn set(&mut self, card: Option<Card>) {
        self.spacing = card.as_ref().and_then(spacing);
        self.asleep = false;
        self.retry_in = if card.is_some() { 0 } else { RETRY_EMPTY_EVERY_TICKS };
        self.card = card;
        self.forget();
    }

    fn forget(&mut self) {
        self.read_at = None;
        self.last = (None, None);
        self.temperature = None;
        self.idle = None;
    }

    /// One pass; the figures are in `last`. A card that is gone is picked again at once, no card is
    /// picked again every `RETRY_EMPTY_EVERY_TICKS`.
    fn read(&mut self, root: &Path, now: Instant) -> UsagePass {
        if self.card.as_ref().is_some_and(|c| !c.dir.exists()) {
            self.set(pick_card(root, &self.hint));
        } else if self.card.is_none() {
            match self.retry_in.checked_sub(1) {
                Some(n) => self.retry_in = n,
                None => self.set(pick_card(root, &self.hint)),
            }
        }
        let Some(card) = &self.card else { return UsagePass::NoCard };
        // runtime_status first, before any usage file is opened: opening one wakes a sleeping card
        // (i915, xe) or holds up one going to sleep.
        if !runtime_active(card) {
            self.forget();
            self.asleep = true;
            return UsagePass::Asleep;
        }
        if self.asleep {
            self.asleep = false;
            self.spacing = spacing(card);
        }
        let due = match (self.spacing, self.read_at) {
            (Some(spacing), Some(at)) => now.duration_since(at) >= spacing,
            _ => true,
        };
        if !due {
            return UsagePass::Repeat;
        }
        self.read_at = Some(now);
        self.last = match card.driver {
            _ if !self.reads_usage => (None, None),
            GpuDriver::Amdgpu => {
                let (busy, vram) = read_amdgpu(card);
                (busy.map(|percent| GpuBusy { percent, idle_based: false }), vram)
            }
            GpuDriver::I915 | GpuDriver::Xe => {
                let idle = idle_ms(card).map(|ms| (ms, now));
                let busy = self.idle.zip(idle).and_then(|(prev, now)| busy_from_idle(prev, now));
                self.idle = idle;
                (busy.map(|percent| GpuBusy { percent, idle_based: true }), None)
            }
        };
        UsagePass::Read
    }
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
