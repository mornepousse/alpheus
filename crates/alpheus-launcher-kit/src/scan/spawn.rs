//! The scan's thread: one at a time, the catalog delivered first, the sources' lines and the recent files second.

use super::catalog::{Catalog, scan};
use super::scan_env::ScanEnv;
use super::source_plan::{SourcePlan, read_plan};
use crate::files::recent;
use crate::files::recent_file::RecentFile;
use crate::files::recent_plan::RecentPlan;
use crate::files::stat;
use crate::sources::entries::Entries;
use alpheus_base::log::write as log;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

pub const SCAN_THREAD: &str = "launcher-scan";

/// Set while a scan thread runs: one scan at a time, so a scan stuck on a
/// hung NFS/FUSE mount cannot pile up one thread per open.
static SCAN_RUNNING: AtomicBool = AtomicBool::new(false);

/// Set while a thread reads sources (up to 8 × 1 s): one run at a time across opens, so a quick
/// close and reopen never piles up a second one. The reopen still gets its apps at once
/// (SCAN_RUNNING is free by then) and adopts the run in flight (`host::entries_are_current`).
static SOURCES_RUNNING: AtomicBool = AtomicBool::new(false);

/// Set while a thread reads the recent files: one read at a time across opens, so a read stuck on a
/// hung NFS home or a dead mount never piles up one thread per open.
static FILES_RUNNING: AtomicBool = AtomicBool::new(false);

/// Clears SCAN_RUNNING when the scan thread's work ends, however it ends
/// (also when the thread cannot start: the closure holding it is dropped).
struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        SCAN_RUNNING.store(false, Ordering::Release);
    }
}

/// Clears SOURCES_RUNNING however the run ends.
struct SourcesRunning;

impl Drop for SourcesRunning {
    fn drop(&mut self) {
        SOURCES_RUNNING.store(false, Ordering::Release);
    }
}

/// Clears FILES_RUNNING however the read ends.
struct FilesRunning;

impl Drop for FilesRunning {
    fn drop(&mut self) {
        FILES_RUNNING.store(false, Ordering::Release);
    }
}

/// One open's second delivery: its sources, unless another open's are still
/// being read (then nothing: this open adopts those). A panic is caught and logged; the entries
/// are then empty, the apps already delivered.
fn read_sources_after(plan: &SourcePlan, run_sources: fn(&SourcePlan) -> Entries, deliver: impl FnOnce(Entries)) {
    if SOURCES_RUNNING.swap(true, Ordering::AcqRel) {
        log("launcher sources: the previous open's are still being read; this open adopts them");
        return;
    }
    let running = SourcesRunning;
    let entries = catch_unwind(AssertUnwindSafe(|| run_sources(plan))).unwrap_or_else(|_| {
        // Fixed words: a payload can quote a source line.
        log("launcher sources failed");
        Entries { sources: plan.sources.clone(), items: Vec::new() }
    });
    // Cleared before `deliver`, for SCAN_RUNNING's reason: a reopen racing the hand-over below.
    drop(running);
    deliver(entries);
}

/// The recent files of the open, after its sources: while another open's read is still running,
/// this open gets an empty list at once (the stuck read's own delivery, if it ever comes, is
/// adopted only by an open still waiting: `host::launcher_files`). A panic is caught and logged;
/// the list is then empty.
pub(super) fn read_files_after(plan: &RecentPlan, run_files: fn(&RecentPlan) -> Vec<RecentFile>, deliver: impl FnOnce(Vec<RecentFile>)) {
    if FILES_RUNNING.swap(true, Ordering::AcqRel) {
        log("launcher files: the previous open's are still being read");
        deliver(Vec::new());
        return;
    }
    let running = FilesRunning;
    let files = catch_unwind(AssertUnwindSafe(|| run_files(plan))).unwrap_or_else(|_| {
        // Fixed words: a payload can quote a path.
        log("launcher files failed");
        Vec::new()
    });
    // Cleared before `deliver`, for SCAN_RUNNING's reason.
    drop(running);
    deliver(files);
}

fn read_real_files(plan: &RecentPlan) -> Vec<RecentFile> {
    recent::read(plan, &stat::stat_real)
}

/// Runs `scan` on a thread named SCAN_THREAD: `deliver` gets the catalog first, as it did before
/// the sources; then, with a `plan`, the same thread reads the sources (`read_sources_after`) and
/// `deliver_entries` gets them — never with no plan; last, with `env.recent`, `deliver_files` gets
/// the recent files (`read_files_after`, never without it). A panic in the scan delivers an empty
/// Catalog. One apps scan at a time: while a previous one runs, Err(WouldBlock) and no thread (no
/// sources either). Err also if the thread cannot start.
pub fn spawn_scan(
    env: ScanEnv,
    plan: Option<SourcePlan>,
    deliver: impl FnOnce(Catalog) + Send + 'static,
    deliver_entries: impl FnOnce(Entries) + Send + 'static,
    deliver_files: impl FnOnce(Vec<RecentFile>) + Send + 'static,
) -> io::Result<()> {
    spawn_with(env, scan, plan, read_plan, deliver, deliver_entries, deliver_files)
}

/// `spawn_scan` with the scan and the source run injected (tests make them panic, or hang).
pub(super) fn spawn_with(
    env: ScanEnv,
    run_scan: fn(&ScanEnv) -> Catalog,
    plan: Option<SourcePlan>,
    run_sources: fn(&SourcePlan) -> Entries,
    deliver: impl FnOnce(Catalog) + Send + 'static,
    deliver_entries: impl FnOnce(Entries) + Send + 'static,
    deliver_files: impl FnOnce(Vec<RecentFile>) + Send + 'static,
) -> io::Result<()> {
    if SCAN_RUNNING.swap(true, Ordering::AcqRel) {
        return Err(io::Error::new(io::ErrorKind::WouldBlock, "the previous scan is still running"));
    }
    let running = Running;
    std::thread::Builder::new().name(SCAN_THREAD.into()).spawn(move || {
        let catalog = catch_unwind(AssertUnwindSafe(|| run_scan(&env))).unwrap_or_else(|_| {
            // Fixed words: a payload can quote a path or a .desktop line.
            log("launcher scan failed");
            Catalog::default()
        });
        // Cleared BEFORE `deliver`, not after: `deliver` hands the catalog to the event loop (a channel
        // send), which may already be processed — and so may trigger a
        // reopen that calls `spawn_scan` again — before this thread's own
        // stack unwinds. A reopen racing that delivery must see SCAN_RUNNING
        // already clear and start a fresh scan of its own, not WouldBlock on
        // a scan that, by the time `deliver` runs, has nothing left to give it.
        drop(running);
        deliver(catalog);
        // The sources, bounded by their own timeouts, then the recent files: a read stuck on a dead
        // mount holds neither the apps nor the sources back.
        if let Some(plan) = plan {
            read_sources_after(&plan, run_sources, deliver_entries);
        }
        if let Some(recent) = &env.recent {
            read_files_after(recent, read_real_files, deliver_files);
        }
    })?;
    Ok(())
}
