//! What /proc/meminfo says: the memory in use and installed, in tenths of GiB.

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
