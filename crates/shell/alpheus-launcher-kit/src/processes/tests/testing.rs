//! What the kill list's tests share: a fake `/proc` and its processes.

use crate::processes::excluded::Excluded;
use alpheus_base::files::testing::TempDir;
use std::fs;
use std::path::Path;

pub(super) const ME: u32 = 1000;

/// What one fake process looks like in the tree.
pub(super) struct Fake<'a> {
    pub(super) pid: i32,
    pub(super) comm: &'a str,
    pub(super) ppid: i32,
    pub(super) uid: u32,
    pub(super) ticks: u64,
    pub(super) start: u64,
    pub(super) pages: u64,
    pub(super) cmdline: &'a [u8],
}

impl Fake<'_> {
    pub(super) fn new(pid: i32, comm: &str) -> Fake<'_> {
        Fake { pid, comm, ppid: 1, uid: ME, ticks: 0, start: 500, pages: 100, cmdline: b"" }
    }
}

/// Writes `fake` under `root` as `/proc/<pid>/{stat,status,statm,cmdline}`.
pub(super) fn write(root: &Path, f: &Fake) {
    let dir = root.join(f.pid.to_string());
    fs::create_dir_all(&dir).unwrap();
    // Fields 4 to 22 after the comm: parent, group, session, tty, tty group, flags, four fault
    // counts, utime, stime, two child times, priority, nice, threads, timer, start time.
    let stat =
        format!("{} ({}) S {} {} {} 0 -1 0 0 0 0 0 {} 0 0 0 20 0 1 0 {} 0 0\n", f.pid, f.comm, f.ppid, f.pid, f.pid, f.ticks, f.start);
    fs::write(dir.join("stat"), stat).unwrap();
    fs::write(dir.join("status"), format!("Name:\t{}\nUid:\t{}\t{}\t{}\t{}\n", f.comm, f.uid, f.uid, f.uid, f.uid)).unwrap();
    fs::write(dir.join("statm"), format!("1000 {} 10 1 0 5 0\n", f.pages)).unwrap();
    fs::write(dir.join("cmdline"), f.cmdline).unwrap();
}

pub(super) fn write_uptime(root: &Path, centiseconds: u64) {
    fs::write(root.join("uptime"), format!("{}.{:02} 99.00\n", centiseconds / 100, centiseconds % 100)).unwrap();
}

pub(super) fn tree(name: &str) -> TempDir {
    let root = TempDir::new(name);
    write_uptime(&root, 10_000);
    root
}

pub(super) fn none() -> Excluded {
    Excluded { pids: Vec::new(), comms: Vec::new() }
}
