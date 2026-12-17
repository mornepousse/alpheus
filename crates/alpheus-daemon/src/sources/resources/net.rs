//! The network and disk figures: the default route's counters and rate, a filesystem's fullness, and
//! the mounts on a network filesystem a disk figure never reads.

use super::*;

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
pub(super) const NETWORK_FS: [&str; 14] =
    ["nfs", "nfs4", "cifs", "smb3", "smbfs", "sshfs", "9p", "ceph", "glusterfs", "davfs", "afs", "lustre", "autofs", "fuse"];

/// FUSE filesystems known to be local: every other `fuse.*` type (sshfs, rclone, gvfs…) counts as
/// remote, as an unknown one could be served over the network.
pub(super) const LOCAL_FUSE: [&str; 3] = ["fuse.gocryptfs", "fuse.cryfs", "fuse.encfs"];

/// Whether a `statvfs` on a filesystem of type `fstype` (mountinfo's field after ` - `) could block.
pub(super) fn remote_fs(fstype: &str) -> bool {
    NETWORK_FS.contains(&fstype) || (fstype.starts_with("fuse.") && !LOCAL_FUSE.contains(&fstype))
}

/// A mount point of `/proc/self/mountinfo`, its `\NNN` octal escapes (a space is `\040`) undone.
pub(super) fn unescape(field: &str) -> PathBuf {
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
