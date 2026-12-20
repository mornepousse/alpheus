use super::*;

/// The resources popup measurements' bar: the module alone (a one-cell-wide click target at the
/// power button's spot), a reading every second.
const RES_POPUP_BAR: &str = "modules = [\"resources\"]\n[resources]\ninterval = 1\n";

/// A click on the resources module, then the line it waits for (`n` of them so far).
fn resources_click(sway: &Sway, d: &Daemon, line: &str, n: usize) {
    sway.click(POWER_BUTTON.0, POWER_BUTTON.1, "button1");
    assert!(d.wait_for_count(line, n, DELAY), "{line} x{n}: {:?}", d.log());
}

/// PSS at rest, the popup open, closed, and after 20 more
/// cycles. The first open's file-backed warm-up (code and font pages) is in `closed`, and the shm
/// pools move on their own (the compositor maps them too), so the closed and cycled bounds read
/// `Pss_Anon` (smaps_rollup: heap, stacks, caches, nothing file-backed or shared); the pools get
/// a looser bound of their own, the whole PSS is printed.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_popup_pss_idle_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("res-popup-cost");
    let (sway, _hypr, d) = start("res-popup-cost", 1, &bus, None, Some(RES_POPUP_BAR), PwDump::Silent);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let (idle, idle_shm) = d.pss_and_shm_kb();
    let idle_anon = d.pss_anon_kb();
    eprintln!("resources popup idle smaps (KB): {}", smaps_breakdown(&d));
    resources_click(&sway, &d, "resources popup shown", 1);
    std::thread::sleep(Duration::from_secs(1)); // configured and painted
    let (open, open_shm) = d.pss_and_shm_kb();
    resources_click(&sway, &d, "popup closed", 1);
    std::thread::sleep(TRAY_SETTLE);
    let (closed, closed_shm) = d.pss_and_shm_kb();
    let closed_anon = d.pss_anon_kb();
    eprintln!("resources popup closed smaps (KB): {}", smaps_breakdown(&d));
    for n in 2..=21 {
        resources_click(&sway, &d, "resources popup shown", n);
        // Mapped (a press in the gap lands on no surface), and open across two ticks (interval = 1): each
        // cycle repaints at least once, so a repaint that keeps something shows in the cycles.
        std::thread::sleep(Duration::from_millis(2100));
        resources_click(&sway, &d, "popup closed", n);
    }
    std::thread::sleep(TRAY_SETTLE);
    let (cycled, cycled_shm) = d.pss_and_shm_kb();
    let cycled_anon = d.pss_anon_kb();
    eprintln!("resources popup smaps after the cycles (KB): {}", smaps_breakdown(&d));
    let (idle_own, closed_own, cycled_own) = (idle - idle_shm, closed - closed_shm, cycled - cycled_shm);
    let open_cost = open.saturating_sub(idle);
    eprintln!(
        "resources popup PSS (KB): {idle} at rest, {open} open (cost {open_cost}), {closed} closed, {cycled} after 20 more cycles; \
         own memory {idle_own} at rest, {closed_own} closed, {cycled_own} cycled; the pools: {idle_shm} at rest, {open_shm} open, \
         {closed_shm} closed, {cycled_shm} cycled; Pss_Anon {idle_anon} at rest, {closed_anon} closed, {cycled_anon} cycled"
    );
    assert!(open < STARTUP_MAX_KB, "{open} KB >= 15 MB: report it, never raise");
    assert!(open_cost <= 1024, "the open popup costs {open_cost} KB (its pool, two buffers, the first open's warm-up: <= 1 MB)");
    assert!(closed_anon <= idle_anon + 256, "closed {closed_anon} KB vs {idle_anon} KB at rest (Pss_Anon): the open popup kept memory");
    assert!(cycled_anon <= closed_anon + 128, "cycled {cycled_anon} KB vs {closed_anon} KB closed (Pss_Anon): 20 cycles must keep nothing");
    assert!(closed_shm <= idle_shm + 128, "the pools closed {closed_shm} KB vs {idle_shm} KB at rest: the popup's pool must go");
}

/// The daemon's `[heap]` mapping in KB (PSS): the main thread's arena, where the loop's allocations
/// land. Far quieter than the whole PSS, which drifts by 0.7-0.9 MB at random moments on this harness.
fn heap_kb(d: &Daemon) -> u64 {
    let t = std::fs::read_to_string(format!("/proc/{}/smaps", d.pid())).unwrap();
    let (mut in_heap, mut kb) = (false, 0);
    for l in t.lines() {
        if let Some(v) = l.strip_prefix("Pss:") {
            if in_heap {
                kb += v.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
            }
        } else if l.split_whitespace().next().is_some_and(|f| f.contains('-') && !f.ends_with(':')) {
            in_heap = l.contains("[heap]");
        }
    }
    kb
}

/// The ring is fixed, so a full and wrapped one keeps nothing more than
/// one half full at 30 s (interval = 1: 60 samples after 60 s, the ring wraps after that). The bound
/// reads `Pss_Anon` (smaps_rollup: no file pages, no shm pools, which are what moves by 0.7-0.9 MB
/// at random on this harness); the whole own memory and the main heap are printed.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_history_full_keeps_nothing_more() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("res-history");
    let (_sway, _hypr, d) = start("res-history", 1, &bus, None, Some(RES_POPUP_BAR), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(30));
    let (early, early_shm) = d.pss_and_shm_kb();
    let heap_early = heap_kb(&d);
    let anon_early = d.pss_anon_kb();
    std::thread::sleep(Duration::from_secs(40)); // 70 s in: the ring is full and has wrapped
    let (late, late_shm) = d.pss_and_shm_kb();
    let heap_late = heap_kb(&d);
    let anon_late = d.pss_anon_kb();
    eprintln!(
        "resources history (KB): own memory {} at 30 s, {} at 70 s; main heap {heap_early} at 30 s, {heap_late} at 70 s; Pss_Anon {anon_early} at 30 s, {anon_late} at 70 s (ring full and wrapped)",
        early - early_shm,
        late - late_shm
    );
    assert!(anon_late <= anon_early + 64, "a full ring grew Pss_Anon by {} KB", anon_late.saturating_sub(anon_early));
}

/// Once the popup closed, no timer, no wake-up. At interval = 60 no resources tick falls in the
/// window, and the whole run starts near a minute's start so the loop's clock, which ticks on the
/// wall clock's minute with or without the clock module, never ticks in it either: any wake-up is
/// the popup's.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_the_resources_popup() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("res-popup-rest");
    let toml = "modules = [\"resources\"]\n[resources]\ninterval = 60\n";
    away_from_the_minute(Duration::from_secs(30));
    let (sway, _hypr, d) = start("res-popup-rest", 1, &bus, None, Some(toml), PwDump::Silent);
    let started = Instant::now();
    for n in 1..=3 {
        resources_click(&sway, &d, "resources popup shown", n);
        std::thread::sleep(Duration::from_millis(300));
        resources_click(&sway, &d, "popup closed", n);
    }
    assert!(started.elapsed() < Duration::from_secs(20), "the cycles took {:?}: the harness was too slow", started.elapsed());
    std::thread::sleep(Duration::from_millis(300));
    const REST: Duration = Duration::from_secs(10);
    assert!(fits_the_minute(REST), "the window would hold the clock's minute tick: the harness was too slow");
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert!(
        started.elapsed() < Duration::from_secs(55),
        "the window ended {:?} after the start: the 60 s tick is too close, the harness was too slow",
        started.elapsed()
    );
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the resources popup");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after the resources popup (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s: the popup left a timer");
    assert!(delta <= 8, "{delta} wake-ups in 10 s");
}

/// The privacy measurements' bar: the sound source (privacy reads its graph), the indicators, the
/// clock. No resources: they tick by design.
const PRIVACY_BAR: &str = "modules = [\"workspaces\", \"window\", \"volume\", \"privacy\", \"clock\"]\n";

/// The microphone glyph in catppuccin's orange (dark without a portal; the default `module_colors`
/// paints nothing else in it on this bar), anywhere on the bar's 22 px.
fn mic_shown(s: &common::Ppm) -> bool {
    let o = preset("catppuccin").unwrap().dark.hues.orange;
    (0..22).any(|y| (0..s.width).any(|x| s.at(x, y) == Some([o.0, o.1, o.2])))
}

/// One capture on the screen, then gone (its 0.5 s off-delay included). `n`: node and link ids apart.
fn capture_cycle(sway: &Sway, d: &Daemon, n: u32) {
    pw_dump_send(&sway.runtime, &capture_delta(200 + n, "firefox", "running", 300 + n, true));
    assert!(sway.wait_for_screen("HEADLESS-1", mic_shown), "capture {n} never shown: {:?}", d.log());
    pw_dump_send(&sway.runtime, &capture_gone(200 + n, 300 + n));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| !mic_shown(s)), "capture {n} never gone: {:?}", d.log());
}

/// PSS idle, a capture shown, ended, then after 20 more capture cycles; each
/// bound against this run's own baseline.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn privacy_pss_with_a_capture_and_after() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("privacy-cost");
    let (sway, _hypr, d) = start("privacy-cost", 1, &bus, None, Some(PRIVACY_BAR), PwDump::Fifo);
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    pw_dump_send(&sway.runtime, &capture_delta(200, "firefox", "running", 300, true));
    assert!(sway.wait_for_screen("HEADLESS-1", mic_shown), "never shown: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // painted
    let shown = d.pss_kb();
    pw_dump_send(&sway.runtime, &capture_gone(200, 300));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| !mic_shown(s)), "never gone: {:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let ended = d.pss_kb();
    for n in 1..=20 {
        capture_cycle(&sway, &d, n);
    }
    std::thread::sleep(TRAY_SETTLE);
    let cycled = d.pss_kb();
    eprintln!("privacy PSS (KB): {idle} idle, {shown} with a capture shown, {ended} once ended, {cycled} after 20 more cycles");
    eprintln!("privacy smaps after the cycles (KB): {}", smaps_breakdown(&d));
    assert!(shown < STARTUP_MAX_KB, "{shown} KB >= 15 MB — report it, never raise");
    assert!(shown <= idle + 512, "shown {shown} KB vs idle {idle} KB: one glyph, a node and a link");
    assert!(ended <= shown + 64, "ended {ended} KB vs shown {shown} KB: the capture must leave nothing");
    assert!(cycled <= ended + 128, "cycled {cycled} KB vs ended {ended} KB: 20 captures must keep nothing");
}

/// Once a capture ended and its glyph went, no timer, no wake-up, no spin.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_capture() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("privacy-rest");
    let (sway, _hypr, d) = start("privacy-rest", 1, &bus, None, Some(PRIVACY_BAR), PwDump::Fifo);
    std::thread::sleep(Duration::from_millis(500)); // pw-dump's initial state read
    const REST: Duration = Duration::from_secs(5);
    away_from_the_minute(REST + Duration::from_secs(3));
    capture_cycle(&sway, &d, 0);
    std::thread::sleep(Duration::from_millis(300));
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after a capture");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after a capture (5 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s: the off-delay's timer must be gone");
    assert!(delta <= 4, "{delta} wake-ups in 5 s");
}

/// A fake `dev/video0` and `proc` for the camera measurements (a fake holder is process 4242), below
/// one guard that removes them.
struct FakeCam(alpheus_common::temp_path::TempPath);

impl FakeCam {
    fn new(name: &str) -> FakeCam {
        let root = alpheus_common::temp_path::TempPath::dir(name);
        std::fs::create_dir_all(root.join("dev")).unwrap();
        std::fs::create_dir_all(root.join("proc")).unwrap();
        std::fs::write(root.join("dev/video0"), "").unwrap();
        FakeCam(root)
    }

    fn bar(&self) -> String {
        format!(
            "{PRIVACY_BAR}[privacy]\ndev_dir = \"{}\"\nproc_dir = \"{}\"\n",
            self.0.join("dev").display(),
            self.0.join("proc").display()
        )
    }

    /// The holder appears or goes, then the node is opened and closed: the watch's trigger.
    fn hold(&self, held: bool) {
        let dir = self.0.join("proc/4242");
        if held {
            std::fs::create_dir_all(dir.join("fd")).unwrap();
            std::fs::write(dir.join("comm"), "fakecam\n").unwrap();
            std::os::unix::fs::symlink(self.0.join("dev/video0"), dir.join("fd/3")).unwrap();
        } else {
            std::fs::remove_dir_all(dir).unwrap();
        }
        drop(std::fs::File::open(self.0.join("dev/video0")).unwrap());
    }
}

/// The camera glyph in catppuccin's green, anywhere on the bar's 22 px (this bar paints no other).
fn camera_shown(s: &common::Ppm) -> bool {
    let g = preset("catppuccin").unwrap().dark.hues.green;
    (0..22).any(|y| (0..s.width).any(|x| s.at(x, y) == Some([g.0, g.1, g.2])))
}

/// One holder on the screen, then gone (the debounce and the 0.5 s off-delay included).
fn camera_cycle(sway: &Sway, d: &Daemon, cam: &FakeCam, n: u32) {
    cam.hold(true);
    assert!(sway.wait_for_screen("HEADLESS-1", camera_shown), "camera {n} never shown: {:?}", d.log());
    cam.hold(false);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| !camera_shown(s)), "camera {n} never gone: {:?}", d.log());
}

/// PSS idle (the watch on, no camera), with a fake holder shown, once
/// gone, and after 20 more cycles; then no wake-up at rest after the holder went.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn privacy_camera_pss_and_rest() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("camera-cost");
    let cam = FakeCam::new("camera-cost");
    let (sway, _hypr, d) = start("camera-cost", 1, &bus, None, Some(&cam.bar()), PwDump::Fifo);
    assert!(d.wait_for("privacy: watching 1 video device(s)", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    cam.hold(true);
    assert!(sway.wait_for_screen("HEADLESS-1", camera_shown), "never shown: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // painted
    let shown = d.pss_kb();
    cam.hold(false);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| !camera_shown(s)), "never gone: {:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let ended = d.pss_kb();
    for n in 1..=20 {
        camera_cycle(&sway, &d, &cam, n);
    }
    std::thread::sleep(TRAY_SETTLE);
    let cycled = d.pss_kb();
    eprintln!("camera PSS (KB): {idle} idle, {shown} with a holder shown, {ended} once gone, {cycled} after 20 more cycles");
    assert!(shown < STARTUP_MAX_KB, "{shown} KB >= 15 MB — report it, never raise");
    assert!(shown <= idle + 512, "shown {shown} KB vs idle {idle} KB: one glyph and a scan");
    assert!(ended <= shown + 64, "ended {ended} KB vs shown {shown} KB: the holder must leave nothing");
    assert!(cycled <= ended + 128, "cycled {cycled} KB vs ended {ended} KB: 20 holders must keep nothing");
    // The loop at rest after the holder went: the scan timer and the off-delay's are gone.
    const REST: Duration = Duration::from_secs(5);
    away_from_the_minute(REST + Duration::from_secs(3));
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after a camera");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after a camera (5 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s: the scan's and the off-delay's timers must be gone");
    assert!(delta <= 4, "{delta} wake-ups in 5 s");
}

/// A fake `/proc` of `pids` processes with `fds` descriptors each, the holder of `video0` in
/// `dev` being pid 1000 + `pids` / 2 on its last descriptor. Returns the proc directory.
fn fake_proc(root: &Path, dev: &Path, pids: u32, fds: u32) -> PathBuf {
    let proc = root.join(format!("proc-{pids}x{fds}"));
    for pid in 1000..1000 + pids {
        let (fd_dir, comm) = (proc.join(pid.to_string()).join("fd"), proc.join(pid.to_string()).join("comm"));
        std::fs::create_dir_all(&fd_dir).unwrap();
        std::fs::write(comm, "worker\n").unwrap();
        for fd in 0..fds {
            let target = if pid == 1000 + pids / 2 && fd == fds - 1 { dev.join("video0") } else { root.join(format!("other{fd}")) };
            std::os::unix::fs::symlink(target, fd_dir.join(fd.to_string())).unwrap();
        }
    }
    proc
}

/// The median and the maximum of 21 scans of `proc`, each finding the one holder.
fn scan_times(proc: &Path, dev: &Path) -> (Duration, Duration) {
    // SAFETY: geteuid(2) cannot fail.
    let uid = unsafe { libc::geteuid() };
    let mut times: Vec<Duration> = (0..21)
        .map(|_| {
            let t = Instant::now();
            let scan = alpheus_daemon::features::privacy::camera::scan(proc, dev, uid, std::process::id());
            let took = t.elapsed();
            assert_eq!(scan.camera.names, ["worker"], "the one holder, found");
            assert!(!scan.bounded);
            took
        })
        .collect();
    times.sort();
    (times[10], times[20])
}

/// One scan of 120 processes with 30 descriptors each (one holder; the
/// daemon scans only its own uid, 93 processes and 2,726 descriptors measured on the workstation)
/// costs at most 10 ms, the median of 21. The scan stays on the event loop. A 500 x 20 tree is timed
/// for the record (the worst case seen), asserted nothing.
#[test]
#[ignore = "release build only (nix develop)"]
fn camera_scan_duration() {
    require_release(cfg!(debug_assertions));
    let root = alpheus_common::temp_path::TempPath::dir("camera-scan");
    let dev = root.join("dev");
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(dev.join("video0"), "").unwrap();
    let (median, max) = scan_times(&fake_proc(&root, &dev, 120, 30), &dev);
    eprintln!("camera scan of 120 processes x 30 descriptors: median {median:?}, max {max:?}");
    let (wide_median, wide_max) = scan_times(&fake_proc(&root, &dev, 500, 20), &dev);
    eprintln!("camera scan of 500 processes x 20 descriptors (not asserted): median {wide_median:?}, max {wide_max:?}");
    assert!(median <= Duration::from_millis(10), "median {median:?} > 10 ms: report to the controller");
}

/// The displays trials' and hotplug's bar: nothing that ticks, so the loop rests between events.
const DISPLAYS_BAR: &str = "modules = [\"workspaces\", \"window\", \"displays\", \"clock\"]\n";

/// The module on at start, with 1 and 3 headless outputs (their heads
/// and modes read), against the same bar without it on this build (the base has no module: its
/// one-time cost is `startup_pss_per_source`'s `everything`, back to back); then no wake-up at rest.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn displays_pss_at_start() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("displays-start");
    let _workstation = Workstation::serve(&bus);
    let off = concat!("modules = [", resting_modules!(), "]\n");
    let on = concat!("modules = [", resting_modules!(), ", \"displays\"]\n");
    let mut report = Vec::new();
    for outputs in [1, 3] {
        let mut kb = [0u64; 2];
        for (i, toml) in [off, on].iter().enumerate() {
            let (sway, _hypr, d) = start(&format!("displays-start-{outputs}-{i}"), outputs, &bus, None, Some(toml), PwDump::Silent);
            if i == 1 {
                outputs_snapshot(&sway, &d, outputs as usize..=outputs as usize); // the heads and their modes read
            }
            std::thread::sleep(TRAY_SETTLE);
            kb[i] = d.pss_kb();
            if i == 1 {
                const REST: Duration = Duration::from_secs(5);
                away_from_the_minute(REST + Duration::from_secs(1));
                displays_rest(&d, REST, &format!("at start on {outputs} output(s)"));
            }
        }
        report.push((outputs, kb[0], kb[1]));
    }
    eprintln!("displays PSS at start (outputs, off KB, on KB): {report:?}");
    for (outputs, off, on) in report {
        assert!(on < STARTUP_MAX_KB, "{on} KB >= 15 MB — report it, never raise");
        assert!(on <= off + 512, "{outputs} output(s): on {on} KB vs off {off} KB: more than 512 KB — report, never raise");
    }
}

/// `outputs-try` of HEADLESS-2 moved to `x`, the rest of it as it is.
fn try_x(s: &wire::Snapshot, x: i32) -> Request {
    let active = output(s, "HEADLESS-2").active.clone().expect("enabled");
    Request::OutputsTry(wire::encode_desired(&[Step { output: "HEADLESS-2".into(), active: Some(Active { x, ..active }) }]))
}

/// HEADLESS-2's x in `s`.
fn x_of(s: &wire::Snapshot) -> i32 {
    output(s, "HEADLESS-2").active.as_ref().expect("enabled").x
}

/// One trial on HEADLESS-2, moved 100 px right, then kept or reverted; returns once the daemon's
/// snapshot shows the outcome with no trial left.
fn trial(sway: &Sway, d: &Daemon, keep: bool) {
    let before = outputs_snapshot(sway, d, 2..=2);
    let (from, to) = (x_of(&before), x_of(&before) + 100);
    assert_eq!(displays(sway, &try_x(&before, to)), Reply::Done, "{:?}", d.log());
    snapshot_until(sway, d, |s| x_of(s) == to && matches!(s.trial, TrialState::Open { .. }));
    let end = if keep { Request::OutputsKeep } else { Request::OutputsRevert };
    assert_eq!(displays(sway, &end), Reply::Done, "{:?}", d.log());
    let x = if keep { to } else { from };
    snapshot_until(sway, d, |s| x_of(s) == x && s.trial == TrialState::None);
}

/// PSS idle, one trial open, once kept, then after 20 more trials (kept
/// and reverted in turn; a timed-out one would take 15 s each); then no wake-up at rest in the
/// 16 s after the last one, its 15 s deadline included.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn displays_pss_after_trials() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("displays-trials");
    let (sway, _hypr, d) = start("displays-trials", 2, &bus, None, Some(DISPLAYS_BAR), PwDump::Silent);
    let before = outputs_snapshot(&sway, &d, 2..=2);
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    let to = x_of(&before) + 100;
    assert_eq!(displays(&sway, &try_x(&before, to)), Reply::Done, "{:?}", d.log());
    snapshot_until(&sway, &d, |s| x_of(s) == to && matches!(s.trial, TrialState::Open { .. }));
    let open = d.pss_kb();
    assert_eq!(displays(&sway, &Request::OutputsKeep), Reply::Done, "{:?}", d.log());
    snapshot_until(&sway, &d, |s| s.trial == TrialState::None);
    std::thread::sleep(TRAY_SETTLE);
    let ((first, first_shm), first_smaps) = (d.pss_and_shm_kb(), smaps_breakdown(&d));
    for n in 0..19 {
        trial(&sway, &d, n % 2 == 0);
    }
    // The last trial ends the run: its 15 s deadline and the watchdog fall inside the rest window,
    // which must not cross the minute (the clock's tick); a trial overrunning on a loaded machine
    // is followed by one more.
    const REST: Duration = Duration::from_secs(16);
    let mut extra = 0;
    loop {
        away_from_the_minute(REST + Duration::from_secs(3));
        trial(&sway, &d, false);
        if fits_the_minute(REST) {
            break;
        }
        extra += 1;
        assert!(extra < 3, "the minute's tick always too close to the window");
    }
    displays_rest(&d, REST, "after the last trial");
    let (cycled, cycled_shm) = d.pss_and_shm_kb(); // settled by the rest window
    let (first_own, cycled_own) = (first - first_shm, cycled - cycled_shm);
    eprintln!(
        "displays trials PSS (KB): {idle} idle, {open} with a trial open, {first} once kept, {cycled} after 20 more trials; \
         without the shm pools: {first_own} once kept, {cycled_own} cycled; the pools: {first_shm} once kept, {cycled_shm} cycled"
    );
    eprintln!("displays smaps once kept (KB): {first_smaps}; after the trials: {}", smaps_breakdown(&d));
    assert!(open < STARTUP_MAX_KB, "{open} KB >= 15 MB — report it, never raise");
    assert!(first <= idle + 512, "kept {first} KB vs idle {idle} KB: more than 512 KB — report, never raise");
    // The shm pools are printed only (`displays_pss_after_plug_unplug_cycles` says why): a moved screen
    // has its bar drawn again, its pool holding one buffer or two (110 or 220 KB) as it happens.
    assert!(cycled_own <= first_own + 128, "cycled {cycled_own} KB vs {first_own} KB without the pools: 20 trials must keep nothing");
}

/// Cycles in `displays_pss_after_plug_unplug_cycles`: one, then the readings every `HOTPLUG_STEP` after it.
const HOTPLUG_CYCLES: usize = 61;
const HOTPLUG_STEP: usize = 20;

/// PSS idle, after one plug and unplug cycle (a screen plugged and unplugged; the profiles
/// (`hotplug_profiles_right`) leave both layouts as the compositor already has them, so no
/// `zwlr_output_configuration_v1` is applied: the apply path is not exercised here, see
/// `displays_pss_after_applied_plugs`), then every 20 more, up to 60; then no wake-up at
/// rest after the last one (its debounce and watchdog inside the window). Bounded on what the
/// daemon keeps, the shm pools left out: 20 cycles ≤ +128 KB, and the next 20 ≤ +32 KB (levelled
/// off). The shm pools are printed only: a bar's pool grows to fit its largest buffer, and SCTK's
/// `RawPool::resize` maps the grown file again, so the pool's PSS counts the pages touched through
/// the new mapping, not its capacity — 0 right after a resize, then whatever the 1920 px and the
/// 1280 px bars drew since (84 to 220 KB measured).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn displays_pss_after_plug_unplug_cycles() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("displays-plug");
    let sway = Sway::start("displays-plug", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    // One profile for a screen that is not there: the start-up evaluation logs its line (none is
    // logged without a profile) first, and none may follow.
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("displays.toml"),
        "[[profile]]\nname = \"Elsewhere\"\n[[profile.display]]\ndescription = \"Nobody P0 X0\"\nmode = \"640x480@60\"\nplacement = { x = 0, y = 0 }\n",
    )
    .unwrap();
    let options = DaemonOptions { bar_toml: Some(DISPLAYS_BAR), system_bus: Some(&bus.address), ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let first = outputs_snapshot(&sway, &d, 1..=1).outputs[0].description.clone();
    assert!(d.wait_for("displays: no profile for these screens", DELAY), "{:?}", d.log());
    std::fs::write(sway.runtime.join("config/alpheus/displays.toml"), hotplug_profiles_right(&first, 3)).unwrap();
    std::thread::sleep(TRAY_SETTLE);
    let (idle, idle_shm) = d.pss_and_shm_kb();
    let quiet = d.log().len();
    plug_unplug(&sway, &d, &first, 1);
    std::thread::sleep(TRAY_SETTLE);
    let mut readings = vec![(1, d.pss_and_shm_kb())];
    let once_smaps = smaps_breakdown(&d);
    for n in 2..HOTPLUG_CYCLES {
        plug_unplug(&sway, &d, &first, n);
        if n % HOTPLUG_STEP == 1 {
            std::thread::sleep(TRAY_SETTLE);
            readings.push((n, d.pss_and_shm_kb()));
        }
    }
    // The last cycle ends the run: the rest window must not cross the minute (the clock's tick);
    // a cycle overrunning on a loaded machine is followed by one more.
    const REST: Duration = Duration::from_secs(10);
    let mut extra = 0;
    loop {
        away_from_the_minute(REST + Duration::from_secs(5));
        plug_unplug(&sway, &d, &first, HOTPLUG_CYCLES + extra);
        // The unplug's evaluation (its 500 ms debounce) still ends, with nothing to apply: let it
        // go by before the rest window.
        std::thread::sleep(Duration::from_secs(1));
        if fits_the_minute(REST) {
            break;
        }
        extra += 1;
        assert!(extra < 3, "the minute's tick always too close to the window");
    }
    displays_rest(&d, REST, "after the last hotplug cycle");
    readings.push((HOTPLUG_CYCLES + extra, d.pss_and_shm_kb())); // settled by the rest window
    let own: Vec<(usize, u64)> = readings.iter().map(|&(n, (total, shm))| (n, total - shm)).collect();
    eprintln!(
        "displays hotplug PSS (KB): {idle} idle ({} without the shm pools, pools {idle_shm}); after n cycles (n, total, pools): {readings:?}; \
         without the pools: {own:?}",
        idle - idle_shm
    );
    eprintln!("displays smaps after one cycle (KB): {once_smaps}; after the last: {}", smaps_breakdown(&d));
    let applied = d.log()[quiet..].iter().filter(|l| l.contains("displays:")).cloned().collect::<Vec<_>>();
    assert!(applied.is_empty(), "no `displays:` line (nothing applied, nothing refused): {applied:?}");
    let (once, once_own, own_20, own_40) = (readings[0].1.0, own[0].1, own[1].1, own[2].1);
    assert!(once <= idle + 512, "one cycle {once} KB vs idle {idle} KB: more than 512 KB — report, never raise");
    assert!(own_20 <= once_own + 128, "{own_20} KB after 20 more cycles vs {once_own} KB without the pools: hotplug must keep nothing");
    assert!(own_40 <= own_20 + 32, "{own_40} KB after 40 cycles vs {own_20} KB after 20, without the pools: still growing");
}

/// Cycles in `displays_pss_after_applied_plugs`: one, 21 and 41.
const APPLY_CYCLES: usize = 41;

/// The apply path: a screen plugged, moved below the first and scaled 1.25 by its profile (one real
/// `zwlr_output_configuration_v1` apply per cycle, the wait being the changed position and scale),
/// then unplugged with no apply after, 41 times. Bounded on the daemon's `Pss_Anon` (heap, stacks,
/// caches), after cycles 1, 21 and 41: 20 cycles <= +128 KB, then the next 20 <= +32 KB (levelled
/// off). The PSS without the shm pools is printed only: it swings with the file-backed font pages
/// (179 to 823 KB between runs), not with what the apply keeps.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn displays_pss_after_applied_plugs() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("displays-apply");
    let sway = Sway::start("displays-apply", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("displays.toml"),
        "[[profile]]\nname = \"Elsewhere\"\n[[profile.display]]\ndescription = \"Nobody P0 X0\"\nmode = \"640x480@60\"\nplacement = { x = 0, y = 0 }\n",
    )
    .unwrap();
    let options = DaemonOptions { bar_toml: Some(DISPLAYS_BAR), system_bus: Some(&bus.address), ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let first = outputs_snapshot(&sway, &d, 1..=1).outputs[0].description.clone();
    assert!(d.wait_for("displays: no profile for these screens", DELAY), "{:?}", d.log());
    std::fs::write(sway.runtime.join("config/alpheus/displays.toml"), hotplug_profiles_below(&first, 3)).unwrap();
    std::thread::sleep(TRAY_SETTLE);
    let (mut own, mut anon) = (Vec::new(), Vec::new());
    for n in 1..=APPLY_CYCLES {
        plug_applied(&sway, &d, &first, n);
        if n % HOTPLUG_STEP == 1 {
            std::thread::sleep(TRAY_SETTLE);
            let (total, shm) = d.pss_and_shm_kb();
            own.push((n, total - shm));
            anon.push((n, d.pss_anon_kb()));
        }
    }
    eprintln!("displays apply PSS without the pools (KB), (cycles, KB): {own:?}; Pss_Anon: {anon:?}; smaps: {}", smaps_breakdown(&d));
    let refused = d.log().iter().filter(|l| l.contains("not re-applied") || l.contains("refused")).cloned().collect::<Vec<_>>();
    assert!(refused.is_empty(), "an apply was refused, the cycles did not all apply: {refused:?}");
    let (once, anon_20, anon_40) = (anon[0].1, anon[1].1, anon[2].1);
    assert!(
        anon_20 <= once + 128,
        "{anon_20} KB after 20 more applied plugs vs {once} KB after one (Pss_Anon): the apply path keeps memory"
    );
    assert!(anon_40 <= anon_20 + 32, "{anon_40} KB after 40 vs {anon_20} KB after 20 (Pss_Anon): still growing");
}
