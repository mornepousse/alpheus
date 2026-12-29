//! The GPU's usage from its card's sysfs files, and the pass that keeps a sleeping card asleep.
//!
//! The card is picked by its driver: amdgpu's busy share, Intel's
//! estimate from idle residency.

use super::*;
use crate::resources::reader::gpu_driver::GpuDriver;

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
pub(super) fn card_temperature(card: &Card) -> Option<i16> {
    entries(&card.dir.join("device/hwmon")).iter().filter_map(|d| read_temperature(&hwmon_temp(d))).max()
}

/// Whether the card drives the panel (`device/boot_vga` reads 1).
pub(super) fn boot_vga(card: &Card) -> bool {
    first_line(&card.dir.join("device/boot_vga")).is_some_and(|b| b == "1")
}

/// The shortest time between two reads of a card's usage or hwmon: its autosuspend delay and a
/// second, so that the card can still fall asleep between them (each read marks it busy). None
/// (every pass) without autosuspend: no readable file, or a negative delay (runtime PM off).
pub(super) fn spacing(card: &Card) -> Option<Duration> {
    let ms: i64 = first_line(&card.dir.join("device/power/autosuspend_delay_ms"))?.parse().ok()?;
    u64::try_from(ms).ok().map(|ms| Duration::from_millis(ms) + Duration::from_secs(1))
}
