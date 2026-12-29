//! The tests of `scan/spawn.rs`.

use super::testing::*;
use crate::files::recent_file::RecentFile;
use crate::files::recent_plan::RecentPlan;
use crate::scan::catalog::{Catalog, scan};
use crate::scan::scan_env::ScanEnv;
use crate::scan::source_plan::SourcePlan;
use crate::scan::source_plan::read_plan;
use crate::scan::spawn::{SCAN_THREAD, read_files_after};
use crate::scan::spawn::{spawn_scan, spawn_with};
use crate::sources::entries::Entries;
use crate::sources::source_entry::SourceEntry;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_config::launcher::source_config::SourceConfig;
use std::fs;
use std::io;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

/// The apps scan alone: no plan, no second delivery.
fn apps_only(env: ScanEnv, run_scan: fn(&ScanEnv) -> Catalog, deliver: impl FnOnce(Catalog) + Send + 'static) -> io::Result<()> {
    spawn_with(env, run_scan, None, read_plan, deliver, |_| {}, |_| {})
}

fn outils() -> SourceConfig {
    SourceConfig {
        name: "Outils".into(),
        list: alpheus_common::exec::argv::Argv::fixed(&["fake-list"]),
        run: alpheus_common::exec::argv::Argv::fixed(&["fake-run", "{line}"]),
    }
}

fn plan(fake: FakeExecutor) -> SourcePlan {
    SourcePlan { sources: vec![outils()], exec: Arc::new(fake) }
}

#[derive(Debug, PartialEq)]
enum Delivered {
    Catalog(Catalog),
    Entries(Entries),
}

/// The spawn tests look for threads by name: one at a time.
static SPAWNS: Mutex<()> = Mutex::new(());

fn scan_threads() -> usize {
    fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        .filter(|t| fs::read_to_string(t.path().join("comm")).is_ok_and(|c| c.trim_end() == SCAN_THREAD))
        .count()
}

fn no_scan_thread_within(limit: Duration) -> bool {
    let start = Instant::now();
    while scan_threads() > 0 {
        if start.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// Holds the injected scan inside its thread until the test lets it go,
/// like a directory on a hung network mount.
static GATE: Mutex<()> = Mutex::new(());

fn stuck_scan(_: &ScanEnv) -> Catalog {
    drop(GATE.lock().unwrap_or_else(|p| p.into_inner()));
    Catalog::default()
}

/// Holds an injected source run until the test lets it go, like a source stuck on its 1 s.
static SOURCE_GATE: Mutex<()> = Mutex::new(());

fn stuck_sources(plan: &SourcePlan) -> Entries {
    drop(SOURCE_GATE.lock().unwrap_or_else(|p| p.into_inner()));
    Entries { sources: plan.sources.clone(), items: vec![] }
}

/// Holds an injected files read until the test lets it go, like an NFS home that never answers.
static FILES_GATE: Mutex<()> = Mutex::new(());

fn stuck_files(_: &RecentPlan) -> Vec<RecentFile> {
    drop(FILES_GATE.lock().unwrap_or_else(|p| p.into_inner()));
    vec![]
}

#[test]
fn spawn_scan_delivers_once_and_the_thread_is_gone() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (_root, env) = tree("spawn");
    let expected = scan(&env);
    let (tx, rx) = mpsc::channel();
    spawn_scan(env, None, move |c| tx.send((c, std::thread::current().name().map(str::to_string))).unwrap(), |_| {}, |_| {}).unwrap();
    let (catalog, thread) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!((catalog, thread.as_deref()), (expected, Some(SCAN_THREAD)));
    assert!(rx.recv_timeout(Duration::from_secs(5)).is_err(), "delivered once, then the sender is dropped");
    assert!(no_scan_thread_within(Duration::from_secs(1)), "the scan thread outlived its delivery");
}

#[test]
fn a_panicking_scan_delivers_an_empty_catalog() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (tx, rx) = mpsc::channel();
    apps_only(empty(), |_| panic!("scan exploded"), move |c| tx.send(c).unwrap()).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Catalog::default());
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

/// `SCAN_RUNNING` must be cleared
/// BEFORE `deliver` runs, not after — simulated here by having `deliver`
/// itself try to start a second scan, exactly like a reopen racing the
/// first scan's own delivery. Before the fix, `_running`'s drop was the
/// closure's own last statement (after `deliver` returned), so this
/// nested attempt would see SCAN_RUNNING still set and be refused
/// (WouldBlock) even though the outer scan has nothing left to give it.
#[test]
fn scan_running_clears_before_deliver_so_a_racing_reopen_is_never_stuck() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (result_tx, result_rx) = mpsc::channel();
    let (inner_tx, inner_rx) = mpsc::channel();
    apps_only(empty(), scan, move |_catalog| {
        let started_again = apps_only(empty(), scan, move |c| inner_tx.send(c).unwrap());
        result_tx.send(started_again.is_ok()).unwrap();
    })
    .unwrap();
    assert!(
        result_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        "a reopen racing the catalog's delivery must see SCAN_RUNNING already clear, not WouldBlock"
    );
    assert_eq!(inner_rx.recv_timeout(Duration::from_secs(5)).unwrap(), Catalog::default());
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

#[test]
fn one_scan_at_a_time() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (tx, rx) = mpsc::channel();
    let gate = GATE.lock().unwrap_or_else(|p| p.into_inner());
    let first = tx.clone();
    apps_only(empty(), stuck_scan, move |c| first.send(c).unwrap()).unwrap();
    let refused = apps_only(empty(), stuck_scan, |_| panic!("a second scan ran")).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::WouldBlock, "{refused}");
    drop(gate);
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Catalog::default());
    assert!(no_scan_thread_within(Duration::from_secs(1)));
    apps_only(empty(), stuck_scan, move |c| tx.send(c).unwrap()).expect("the next open scans again");
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Catalog::default());
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

#[test]
fn sources_are_read_after_the_apps_and_delivered_second() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let fake = FakeExecutor::new();
    let out = "Captures · Zone\nVerrouiller\n".as_bytes().to_vec();
    fake.capture_ok("fake-list", Captured { stdout: out, end: CaptureEnd::Exited(Some(0)) });
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    spawn_scan(
        empty(),
        Some(plan(fake)),
        move |c| tx.send((Delivered::Catalog(c), std::thread::current().name().map(str::to_string))).unwrap(),
        move |e| tx2.send((Delivered::Entries(e), std::thread::current().name().map(str::to_string))).unwrap(),
        |_| {},
    )
    .unwrap();
    let thread = Some(SCAN_THREAD.to_string());
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), (Delivered::Catalog(Catalog::default()), thread.clone()));
    let expected =
        Entries { sources: vec![outils()], items: vec![SourceEntry::new(0, "Captures · Zone"), SourceEntry::new(0, "Verrouiller")] };
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), (Delivered::Entries(expected), thread), "second, on the same thread");
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

#[test]
fn with_no_source_there_is_no_second_delivery() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (tx, rx) = mpsc::channel();
    let (etx, erx) = mpsc::channel::<Entries>();
    spawn_scan(empty(), None, move |c| tx.send(c).unwrap(), move |e| etx.send(e).unwrap(), |_| {}).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Catalog::default());
    assert!(erx.recv_timeout(Duration::from_secs(1)).is_err(), "never called: its sender went with the thread");
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

#[test]
fn a_panicking_source_run_loses_its_entries_never_the_apps() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    spawn_with(
        empty(),
        scan,
        Some(plan(FakeExecutor::new())),
        |_| panic!("source exploded"),
        move |c| tx.send(Delivered::Catalog(c)).unwrap(),
        move |e| tx2.send(Delivered::Entries(e)).unwrap(),
        |_| {},
    )
    .unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Delivered::Catalog(Catalog::default()));
    let none = Entries { sources: vec![outils()], items: vec![] };
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Delivered::Entries(none));
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

/// Closed and reopened while the first open's sources still run.
#[test]
fn one_source_run_at_a_time_and_a_reopen_still_gets_its_apps() {
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let (tx, rx) = mpsc::channel();
    let gate = SOURCE_GATE.lock().unwrap_or_else(|p| p.into_inner());
    let (c1, e1) = (tx.clone(), tx.clone());
    spawn_with(
        empty(),
        scan,
        Some(plan(FakeExecutor::new())),
        stuck_sources,
        move |_| c1.send("catalog 1").unwrap(),
        move |_| e1.send("entries 1").unwrap(),
        |_| {},
    )
    .unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "catalog 1");
    let (c2, e2) = (tx.clone(), tx.clone());
    spawn_with(
        empty(),
        scan,
        Some(plan(FakeExecutor::new())),
        stuck_sources,
        move |_| c2.send("catalog 2").unwrap(),
        move |_| e2.send("entries 2").unwrap(),
        |_| {},
    )
    .expect("the apps scan is free again");
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "catalog 2", "the reopen gets its apps at once");
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "nothing else while the run is stuck");
    drop(gate);
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "entries 1", "the run in flight delivers; the reopen adopts it");
    drop(tx);
    assert!(rx.recv_timeout(Duration::from_secs(1)).is_err(), "no second source run was started");
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

/// The recent files are a delivery of their own, after the catalog and the sources, and only with a
/// plan: the apps never wait for the xbel or a `stat`, and a files read stuck on a dead mount never
/// holds the sources back.
#[test]
fn the_files_come_second_and_only_with_a_plan() {
    use crate::files::recent_plan::RecentPlan;
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let d = temp("recent-files");
    fs::write(d.join("recently-used.xbel"), "<bookmark href=\"file:///home/user/a.txt\" modified=\"2026-12-14T09:00:00Z\"></bookmark>")
        .unwrap();
    fs::write(d.join("mountinfo"), "1 0 0:1 / / rw - ext4 a rw\n").unwrap();
    let fake = FakeExecutor::new();
    fake.capture_ok("fake-list", Captured { stdout: b"x\n".to_vec(), end: CaptureEnd::Exited(Some(0)) });
    let mut env = empty();
    env.recent = Some(RecentPlan { xbel: d.join("recently-used.xbel"), mountinfo: d.join("mountinfo"), limit: 10 });
    let (tx, rx) = mpsc::channel();
    let (t2, t3) = (tx.clone(), tx.clone());
    spawn_scan(
        env,
        Some(plan(fake)),
        move |_| tx.send("catalog".to_string()).unwrap(),
        move |_| t2.send("entries".to_string()).unwrap(),
        move |f| t3.send(format!("files {}", f.iter().map(|f| f.path.as_str()).collect::<Vec<_>>().join(","))).unwrap(),
    )
    .unwrap();
    let got: Vec<String> = (0..3).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
    assert_eq!(got, ["catalog", "entries", "files /home/user/a.txt"]);
    assert!(no_scan_thread_within(Duration::from_secs(1)));
    // No plan, no delivery.
    let (tx, rx) = mpsc::channel::<Vec<RecentFile>>();
    spawn_scan(empty(), None, |_| {}, |_| {}, move |f| tx.send(f).unwrap()).unwrap();
    assert!(rx.recv_timeout(Duration::from_secs(1)).is_err(), "never called: its sender went with the thread");
    assert!(no_scan_thread_within(Duration::from_secs(1)));
}

/// A second open while the first open's files read hangs: no second read, no second thread stuck
/// on the same mount; it gets an empty list at once.
#[test]
fn one_files_read_at_a_time_and_a_reopen_gets_an_empty_list() {
    static SECOND_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let _serial = SPAWNS.lock().unwrap_or_else(|p| p.into_inner());
    let plan = RecentPlan { xbel: "/none".into(), mountinfo: "/none".into(), limit: 10 };
    let gate = FILES_GATE.lock().unwrap_or_else(|p| p.into_inner());
    let (tx, rx) = mpsc::channel();
    let first = {
        let (plan, tx) = (plan.clone(), tx.clone());
        std::thread::spawn(move || read_files_after(&plan, stuck_files, move |f| tx.send(("first", f.len())).unwrap()))
    };
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "the first read is stuck");
    let calls = std::sync::atomic::AtomicUsize::new(0);
    read_files_after(
        &plan,
        |_| {
            SECOND_READS.fetch_add(1, Ordering::Relaxed);
            vec![]
        },
        |f| {
            calls.fetch_add(1, Ordering::Relaxed);
            assert!(f.is_empty());
        },
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1, "the reopen is answered with an empty list");
    assert_eq!(SECOND_READS.load(Ordering::Relaxed), 0, "a second read started while the first is stuck");
    drop(gate);
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), ("first", 0));
    first.join().unwrap();
    // Free again: the next open reads.
    let (tx2, rx2) = mpsc::channel();
    read_files_after(&plan, |_| vec![], move |f| tx2.send(f.len()).unwrap());
    assert_eq!(rx2.recv_timeout(Duration::from_secs(1)).unwrap(), 0);
}
