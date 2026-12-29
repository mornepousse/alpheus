//! The snapshot of one user's processes from a `/proc`-shaped folder, and a pid's ancestors.

use super::proc_sample::ProcSample;
use alpheus_base::sys::calls::owner;
use std::fs;
use std::io::Read;
use std::path::Path;

/// Most processes one snapshot keeps.
pub const MAX_PROCESSES: usize = 4096;
/// Most bytes of a command line kept, and shown.
pub const CMDLINE_MAX: usize = 512;
/// Most parents `ancestors` follows: far more than a session is deep.
const ANCESTORS_MAX: usize = 64;

/// What the list needs of a `stat` line.
struct Stat {
    name: String,
    ppid: i32,
    ticks: u64,
    start: u64,
}

/// The kernel's page size in kilobytes (`statm` counts pages).
pub fn page_kb() -> u64 {
    // SAFETY: sysconf(3) only reads a system constant and takes no pointer.
    let bytes = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    u64::try_from(bytes).unwrap_or(4096) / 1024
}

/// The kernel's clock ticks per second (`stat` times are in ticks).
pub fn clock_ticks_per_second() -> u64 {
    // SAFETY: sysconf(3) only reads a system constant and takes no pointer.
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    u64::try_from(ticks).ok().filter(|t| *t > 0).unwrap_or(100)
}

/// The processes of user `uid` under `root` (`/proc`), at most `max` of them, in directory order.
/// A process that goes away between the reads, or whose files do not parse, is skipped.
pub fn snapshot(root: &Path, uid: u32, max: usize) -> Vec<ProcSample> {
    let Ok(entries) = fs::read_dir(root) else { return Vec::new() };
    let uptime_cs = read_uptime_cs(root).unwrap_or(0);
    let page = page_kb();
    let mut samples = Vec::new();
    for entry in entries.flatten() {
        if samples.len() >= max {
            break;
        }
        // Only the numeric folders are processes (`/proc/sys`, `/proc/net`... are not).
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        if let Some(sample) = read_process(&entry.path(), pid, uid, page, uptime_cs) {
            samples.push(sample);
        }
    }
    samples
}

/// The first number of `uptime`, in hundredths of a second.
fn read_uptime_cs(root: &Path) -> Option<u64> {
    let text = fs::read_to_string(root.join("uptime")).ok()?;
    let seconds: f64 = text.split_whitespace().next()?.parse().ok()?;
    Some((seconds * 100.0).round() as u64)
}

/// One process folder as a sample; None when it is not `uid`'s or a file is missing or odd.
fn read_process(dir: &Path, pid: i32, uid: u32, page_kb: u64, uptime_cs: u64) -> Option<ProcSample> {
    // The owner first: most of what `/proc` lists belongs to someone else and costs one read.
    let status = fs::read_to_string(dir.join("status")).ok()?;
    if owner(&status)? != uid {
        return None;
    }
    let stat = parse_stat(&fs::read(dir.join("stat")).ok()?)?;
    let statm = fs::read_to_string(dir.join("statm")).ok()?;
    // `statm`: size, then resident pages.
    let resident: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(ProcSample {
        pid,
        start: stat.start,
        name: stat.name,
        cmdline: read_cmdline(&dir.join("cmdline")),
        rss_kb: resident.saturating_mul(page_kb),
        ticks: stat.ticks,
        uptime_cs,
    })
}

/// A `stat` line: `pid (comm) state field4 field5 ...`. The name may hold spaces and
/// parentheses, so it ends at the last `)`; the fields count from the one after it.
fn parse_stat(bytes: &[u8]) -> Option<Stat> {
    let text = String::from_utf8_lossy(bytes);
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close < open {
        return None;
    }
    // `after[0]` is the state (field 3), so field `n` is `after[n - 3]`.
    let after: Vec<&str> = text[close + 1..].split_whitespace().collect();
    let field = |n: usize| -> Option<u64> { after.get(n - 3)?.parse().ok() };
    // A name is cleaned like a command line: `prctl(PR_SET_NAME)` can put an escape or a newline in it.
    let name = text[open + 1..close].chars().filter(|c| !c.is_control()).collect();
    let ppid = i32::try_from(field(4)?).ok()?;
    Some(Stat { name, ppid, ticks: field(14)?.saturating_add(field(15)?), start: field(22)? })
}

/// A command line: its arguments joined by spaces, at most `CMDLINE_MAX` bytes read, with the
/// control characters (an escape sequence in an argument) taken out. Empty when unreadable.
fn read_cmdline(path: &Path) -> String {
    let Ok(file) = fs::File::open(path) else { return String::new() };
    let mut raw = Vec::with_capacity(CMDLINE_MAX);
    if file.take(CMDLINE_MAX as u64).read_to_end(&mut raw).is_err() {
        return String::new();
    }
    // Arguments are NUL-separated, and the last one ends with a NUL too.
    let spaced: Vec<u8> = raw.iter().map(|b| if *b == 0 { b' ' } else { *b }).collect();
    let text = String::from_utf8_lossy(&spaced);
    text.trim_end().chars().filter(|c| !c.is_control()).collect()
}

/// The parents of `pid` under `root` (`/proc`), nearest first, up to init (not included): whoever
/// owns them. The kill list never offers them: ending the compositor's launcher script, or the
/// shell that started alpheus, may end the session. The walk ends on a loop, a parent whose `stat`
/// cannot be read (that parent is still listed), or `ANCESTORS_MAX` steps.
pub fn ancestors(root: &Path, pid: i32) -> Vec<i32> {
    let mut found = Vec::new();
    let mut at = pid;
    for _ in 0..ANCESTORS_MAX {
        let Some(stat) = fs::read(root.join(at.to_string()).join("stat")).ok().and_then(|b| parse_stat(&b)) else { break };
        if stat.ppid <= 1 || stat.ppid == pid || found.contains(&stat.ppid) {
            break;
        }
        found.push(stat.ppid);
        at = stat.ppid;
    }
    found
}

/// The start time of `pid` under `root` (`/proc`), from `stat`; None when it is gone or odd.
pub fn start_time_in(root: &Path, pid: i32) -> Option<u64> {
    Some(parse_stat(&fs::read(root.join(pid.to_string()).join("stat")).ok()?)?.start)
}
