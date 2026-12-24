use super::*;

// ---- Shield mode: the module, the row, the blocked-USB detail ----

/// A daemon with the Shield module and the quick panel (the Shield row is the panel's first: no
/// sound, no D-Bus services, no backlight), the `fake-shield` stub of the tests on a private `PATH`
/// (never a real `pkexec`, `usbguard` or `systemctl`) and a private, empty system bus.
struct ShieldBed {
    sway: Sway,
    _hypr: FakeHyprland,
    d: Daemon,
    flag: PathBuf,
    record: PathBuf,
    _system: PrivateBus,
}

/// `configured`: `[shield]` is written; `flag_present`: the flag exists before the daemon starts (the
/// mode is on); `devices`: how many blocked devices `fake-shield list` prints.
fn shield_bed(name: &str, configured: bool, flag_present: bool, devices: usize) -> ShieldBed {
    let system = PrivateBus::start(&format!("{name}-system"));
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let flag = sway.runtime.join("shield-state/flag");
    let record = sway.runtime.join("shield-record");
    shield_stub(&sway, &flag, &record, devices, 0);
    if flag_present {
        std::fs::write(&flag, "").unwrap();
    }
    let table = if configured {
        format!(
            "[shield]\nflag = {:?}\non = [\"fake-shield\", \"on\"]\noff = [\"fake-shield\", \"off\"]\nblocked = [\"fake-shield\", \"list\"]\nallow = [\"fake-shield\", \"allow\", \"{{id}}\"]\n",
            flag.display().to_string()
        )
    } else {
        String::new()
    };
    let toml =
        format!("modules = [\"quick\", \"shield\"]\n[osd]\nbacklight_dir = \"{}\"\n{table}", sway.runtime.join("no-backlight").display());
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(&toml), pw_dump: PwDump::Empty, system_bus: Some(&system.address), ..DaemonOptions::default() },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    ShieldBed { sway, _hypr: hypr, d, flag, record, _system: system }
}

impl ShieldBed {
    fn lists(&self) -> usize {
        shield_record(&self.record).iter().filter(|l| l.as_str() == "list").count()
    }

    /// Waits until `fake-shield list` ran `n` times in all.
    fn wait_lists(&self, n: usize) {
        let t = Instant::now();
        while self.lists() < n {
            assert!(t.elapsed() < DELAY, "{n} listings: {:?} {:?}", shield_record(&self.record), self.d.log());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn toggle(&self) {
        assert_eq!(launcher(&self.sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
    }

    fn key(&self, name: &str) {
        assert!(wtype(&self.sway, &["-s", "300", "-k", name]).success());
    }

    /// The `n`-th open of the panel by the verb, Enter on the Shield row (its detail: one listing),
    /// then, past SCTK's key repeat (it fires once about 0.6 s after a press),
    /// the close by the verb.
    fn detail_cycle(&self, n: usize) {
        self.toggle();
        assert!(self.d.wait_for_count("quick shown", n, DELAY), "{:?}", self.d.log());
        let line = self.d.log().into_iter().rev().find(|l| l.contains("quick shown")).unwrap();
        assert!(line.contains("quick shown (rows: shield"), "the Shield row is first: {line}");
        self.key("Return");
        self.wait_lists(n);
        std::thread::sleep(Duration::from_millis(1400)); // the listing drawn, the key's repeat timer fired
        self.toggle();
        assert!(self.d.wait_for_count("popup closed", n, DELAY), "{:?}", self.d.log());
    }
}

/// The module at rest, unconfigured (nothing exists), configured with the mode off,
/// configured with it on (the glyph drawn). Anonymous memory: configured at most 64 KB over
/// unconfigured; the total PSS is printed (file pages and the machine's page cache move it ±200 KB).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn shield_pss_at_rest_unconfigured_and_configured() {
    require_release(cfg!(debug_assertions));
    let mut report = Vec::new();
    for (what, configured, present) in [("unconfigured", false, false), ("configured, off", true, false), ("configured, on", true, true)] {
        let bed = shield_bed(&format!("shield-rest-{}", report.len()), configured, present, 10);
        std::thread::sleep(TRAY_SETTLE);
        report.push((what, bed.d.pss_kb(), anon_kb(&bed.d)));
    }
    eprintln!("shield at rest, (PSS KB, anonymous KB): {report:?}");
    let anon = |w: &str| report.iter().find(|(what, ..)| *what == w).map(|(.., a)| *a).unwrap();
    for w in ["configured, off", "configured, on"] {
        assert!(anon(w) <= anon("unconfigured") + 64, "{w}: {} KB anonymous vs {} KB unconfigured", anon(w), anon("unconfigured"));
    }
}

/// The detail open on 10 blocked devices, closed, and after 10 more cycles. The leak
/// bounds are on anonymous memory (the shm pools apart), as the other panels' details.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn shield_pss_detail_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bed = shield_bed("shield-detail-cost", true, true, 10);
    let d = &bed.d;
    std::thread::sleep(TRAY_SETTLE);
    let (idle, idle_shm) = d.pss_and_shm_kb();
    let idle_anon = anon_kb(d);
    let idle_map = smaps_by_mapping(d);
    bed.toggle();
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    bed.key("Return");
    bed.wait_lists(1);
    std::thread::sleep(Duration::from_secs(1)); // read, published and painted
    let (open, open_shm) = d.pss_and_shm_kb();
    let open_anon = anon_kb(d);
    std::thread::sleep(Duration::from_millis(500)); // past the key's repeat and the open's debounce
    bed.toggle();
    assert!(d.wait_for("popup closed", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let (closed, closed_shm) = d.pss_and_shm_kb();
    let closed_anon = anon_kb(d);
    let closed_map = smaps_by_mapping(d);
    eprintln!("shield detail smaps, idle to closed (KB): {}", smaps_moved(&idle_map, &closed_map));
    for n in 2..=11 {
        bed.detail_cycle(n);
    }
    std::thread::sleep(TRAY_SETTLE);
    let (cycled, cycled_shm) = d.pss_and_shm_kb();
    let cycled_anon = anon_kb(d);
    eprintln!("shield detail smaps, closed to cycled (KB): {}", smaps_moved(&closed_map, &smaps_by_mapping(d)));
    eprintln!(
        "shield detail PSS (KB): {idle} at rest, {open} with the detail open on 10 devices (cost {}), {closed} closed, \
         {cycled} after 10 more cycles; the pools: {idle_shm} at rest, {open_shm} open, {closed_shm} closed, {cycled_shm} cycled; \
         anonymous: {idle_anon} at rest, {open_anon} open, {closed_anon} closed, {cycled_anon} cycled",
        open.saturating_sub(idle)
    );
    assert!(open < STARTUP_MAX_KB, "{open} KB >= 15 MB — report it, never raise");
    assert!(
        closed_anon <= idle_anon + ANON_CLOSED,
        "closed {closed_anon} KB anonymous vs {idle_anon} KB at rest: more than the first open's heap (glyph caches)"
    );
    assert!(
        cycled_anon <= closed_anon + ANON_CYCLED,
        "cycled {cycled_anon} KB anonymous vs {closed_anon} KB closed: 10 cycles must keep nothing"
    );
    assert!(closed_shm <= idle_shm + 128, "the pools closed {closed_shm} KB vs {idle_shm} KB at rest: the popup's pool kept");
}

/// One window of `REST` away from the minute's tick: the loop thread and the whole daemon.
fn shield_rest_window(d: &Daemon, what: &str) {
    const REST: Duration = Duration::from_secs(5);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, what);
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest, {what} (5 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{what}: {main_delta} loop-thread wake-ups in 5 s");
    assert_eq!(delta, 0, "{what}: {delta} wake-ups in 5 s");
}

/// 0 loop (and whole-daemon) wake-ups at rest with the mode off, with it on, and
/// after a detail cycle (the window starting within a second of the close: a one-second timer left
/// armed, or the switch's grace timer not disarmed, would fall inside it).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_shield() {
    require_release(cfg!(debug_assertions));
    let bed = shield_bed("shield-wake", true, false, 10);
    let d = &bed.d;
    away_from_the_minute(Duration::from_secs(20));
    std::thread::sleep(Duration::from_secs(1)); // the first reading of the flag, the bar drawn
    shield_rest_window(d, "configured, off");
    // The mode comes on from outside: the flag's watch reads it (no polling).
    std::fs::write(&bed.flag, "").unwrap();
    assert!(d.wait_for("shield: now on", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    shield_rest_window(d, "configured, on");
    bed.detail_cycle(1);
    let closed_at = Instant::now();
    std::thread::sleep(Duration::from_millis(300));
    assert!(closed_at.elapsed() < Duration::from_millis(900));
    shield_rest_window(d, "after a detail cycle");
}

/// The workers live only while a job runs: after a switch (through the panel's Space
/// key) and a listing the daemon's thread count is back to its baseline within 3 s.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn shield_threads_back_to_baseline() {
    require_release(cfg!(debug_assertions));
    let bed = shield_bed("shield-threads", true, false, 10);
    let d = &bed.d;
    let baseline = wait_for_stable_threads(d, Duration::from_secs(5));
    bed.toggle();
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    bed.key("space"); // the switch on
    assert!(d.wait_for("shield: now on", DELAY), "{:?}", d.log());
    bed.key("Return"); // the detail: one listing
    bed.wait_lists(1);
    std::thread::sleep(Duration::from_millis(500));
    bed.toggle();
    assert!(d.wait_for("popup closed", DELAY), "{:?}", d.log());
    let t = Instant::now();
    let mut last = d.threads();
    while last != baseline && t.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(50));
        last = d.threads();
    }
    eprintln!("shield threads: baseline {baseline}, {last} {:?} after the switch and the listing", t.elapsed());
    assert_eq!(last, baseline, "threads {last} vs the baseline {baseline} 3 s after a switch and a listing");
}

// ---- the kill list ----
//
// The list shows the real processes of the user running the test, so these tests only ever open
// it, filter nothing and press nothing that signals: Ctrl+Enter asks, and no Enter is ever sent.

/// One `--kill` cycle, closed by the verb: the n-th open is shown and its second sample (300 ms
/// after the open) is taken before the reading. Returns (PSS, anonymous) in KB with the list open.
fn kill_cycle(sway: &Sway, d: &Daemon, n: usize) -> (u64, u64) {
    assert_eq!(launcher(sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE + Duration::from_millis(300));
    let open = (d.pss_kb(), anon_kb(d));
    assert_eq!(launcher(sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for_count("launcher closed (", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    open
}

/// Once the kill list closed, however it was left (the verb, a force-kill question pending, a
/// question expired), no timer, no wake-up, no spin, no thread.
#[test]
#[ignore = "headless sway, wtype and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_kill_list() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kill-rest");
    let (sway, _hypr, d) = start_launcher("kill-rest", &bus, Some(AT_REST), &[], None);
    std::thread::sleep(Duration::from_secs(2));
    let threads = d.threads();
    // Closed by the verb, after the second sample.
    kill_cycle(&sway, &d, 1);
    // A force-kill question pending (Ctrl+Enter asks and sends nothing), the box closed by the verb
    // inside its 3 s; wtype keeps its keyboard up meanwhile, so nothing but the verb closes the box.
    assert_eq!(launcher(&sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 2, DELAY), "{:?}", d.log());
    let held = wtype_spawn(&sway, &["-s", "300", "-M", "ctrl", "-k", "Return", "-m", "ctrl", "-s", "20000"]);
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(launcher(&sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for_count("launcher closed (", 2, DELAY), "{:?}", d.log());
    drop(held);
    // A question left to run out (3.5 s), the box then closed by Escape.
    assert_eq!(launcher(&sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 3, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-M", "ctrl", "-k", "Return", "-m", "ctrl", "-s", "3500", "-k", "Escape"]).success());
    assert!(d.wait_for_count("launcher closed (", 3, DELAY), "{:?}", d.log());
    assert_eq!(d.count("kill list: signal"), 0, "nothing was ever signalled: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(3));
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after a kill list");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!(
        "wake-ups at rest after a kill list (5 s): {delta} whole daemon, {main_delta} loop thread; threads {} -> {}",
        threads,
        d.threads()
    );
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s after a kill list");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after a kill list");
    assert_eq!(d.threads(), threads, "no thread left behind");
}

/// The cost of the list: PSS and anonymous memory with it open on this machine's own processes,
/// closed again, and after 20 more cycles. Total PSS moves with the page cache, so the bounds are
/// on anonymous memory, as the Tools menu's.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn kill_list_pss_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kill-cost");
    let (sway, _hypr, d) = start_launcher("kill-cost", &bus, Some(AT_REST), &[], None);
    std::thread::sleep(Duration::from_secs(3));
    let threads = d.threads();
    let cold = (d.pss_kb(), anon_kb(&d));
    let first_open = kill_cycle(&sway, &d, 1);
    let closed = (d.pss_kb(), anon_kb(&d));
    let open = kill_cycle(&sway, &d, 2);
    let again = (d.pss_kb(), anon_kb(&d));
    for n in 3..=22 {
        kill_cycle(&sway, &d, n);
    }
    let cycled = (d.pss_kb(), anon_kb(&d));
    eprintln!(
        "kill list PSS (KB): cold {}, first open {}, closed {}, open {} (+{}), closed again {}, after 20 more {}",
        cold.0,
        first_open.0,
        closed.0,
        open.0,
        open.0.saturating_sub(closed.0),
        again.0,
        cycled.0
    );
    eprintln!(
        "kill list anonymous (KB): cold {}, closed {}, open {} (+{}), closed again {} ({:+}), after 20 more {} ({:+}); threads {threads} -> {}",
        cold.1,
        closed.1,
        open.1,
        open.1 as i64 - closed.1 as i64,
        again.1,
        again.1 as i64 - closed.1 as i64,
        cycled.1,
        cycled.1 as i64 - again.1 as i64,
        d.threads()
    );
    assert!(again.1 <= closed.1 + 256, "closed again {} KB anon vs {} KB before: more than 256 KB kept", again.1, closed.1);
    assert!(cycled.1 <= again.1 + 128, "20 more cycles: {} KB anon vs {} KB: more than 128 KB kept", cycled.1, again.1);
    assert_eq!(d.threads(), threads, "no thread left behind");
}

/// One selection of the area selector through the socket: the verb, a drag that confirms (`n` odd)
/// or a typed Escape (`n` even), and the n-th close of any reason.
fn selection(sway: &Sway, d: &Daemon, n: usize) {
    assert_eq!(launcher(sway, &Request::Capture(CaptureVerb::Select)), Reply::Done);
    assert!(d.wait_for_count("capture: selector shown", n, DELAY), "{:?}", d.log());
    sway.hover(60, 60);
    if n % 2 == 1 {
        sway.drag((100, 100), (500, 400), false);
    } else {
        assert!(wtype(sway, &["-s", "300", "-k", "Escape"]).success());
    }
    assert!(d.wait_for_count("capture: selector closed (", n, DELAY), "{:?}", d.log());
}

/// The area selector: the daemon's own memory is back within 64 KB after 10 more selections (its
/// two full-output frames live in an shm pool that goes with the surface), no thread is left, and
/// nothing wakes the loop at rest afterwards. The cost while open is printed for
/// docs/measurements.md.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_an_area_capture() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("selector-rest");
    let (sway, _hypr, d) = start_launcher("selector-rest", &bus, Some(AT_REST), &[], None);
    std::thread::sleep(Duration::from_secs(2));
    sway.hover(50, 50);
    let threads = d.threads();
    let at_rest = d.pss_kb();
    // The first selection warms the glyph cache and the keymap: the baseline is after it.
    selection(&sway, &d, 1);
    selection(&sway, &d, 2);
    std::thread::sleep(Duration::from_secs(1));
    let baseline = d.anonymous_kb();
    // The cost while open, a drag held down.
    assert_eq!(launcher(&sway, &Request::Capture(CaptureVerb::Select)), Reply::Done);
    assert!(d.wait_for_count("capture: selector shown", 3, DELAY), "{:?}", d.log());
    sway.hover(60, 60);
    sway.drag((100, 100), (500, 400), true);
    std::thread::sleep(Duration::from_millis(500));
    let (open, open_shm) = d.pss_and_shm_kb();
    sway.release_drag();
    assert!(d.wait_for_count("capture: selector closed (", 3, DELAY), "{:?}", d.log());
    for n in 4..=13 {
        selection(&sway, &d, n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.anonymous_kb();
    eprintln!(
        "area selector: PSS {at_rest} KB at rest, {open} KB open (+{} KB, of which the shm pool {open_shm} KB); \
         anonymous {baseline} KB after 2 selections, {end} KB after 10 more; threads {} (before: {threads})",
        open.saturating_sub(at_rest),
        d.threads()
    );
    assert!(end <= baseline + 64, "10 selections grew the daemon's anonymous memory: {baseline} -> {end} KB");
    assert_eq!(d.threads(), threads, "no thread left by the selector");
    std::thread::sleep(Duration::from_secs(3));
    let (before, ticks) = (d.wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.wakeups().saturating_sub(before);
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon after an area selection");
    eprintln!("wake-ups at rest after an area selection (5 s): {delta}");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after the selector was used");
}

/// One colour pick through the socket, the n-th: the picker opens over the frozen output, a click
/// picks, and its value goes to the copy command (`cat`, its output discarded).
fn colour_pick(sway: &Sway, d: &Daemon, n: usize) {
    assert_eq!(launcher(sway, &Request::Capture(CaptureVerb::Pick)), Reply::Done);
    assert!(d.wait_for_count("capture: picker shown", n, DELAY), "{:?}", d.log());
    sway.hover(300 + n as u32, 300);
    sway.click(300 + n as u32, 300, "button1");
    assert!(d.wait_for_count("capture: colour copied", n, DELAY), "{:?}", d.log());
}

/// The colour picker: the daemon's own anonymous memory is back within 64 KB after 10 more picks
/// (the frozen frame, the surface's pool and the worker go with each), no thread is left, and nothing
/// wakes the loop at rest afterwards. The cost while open is printed for docs/measurements.md.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_colour_pick() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("pick-rest");
    let (sway, _hypr, d) = start_launcher("pick-rest", &bus, Some(AT_REST), &[], Some(&|_| "copy = [\"cat\"]\n".to_string()));
    std::thread::sleep(Duration::from_secs(2));
    sway.hover(50, 50);
    let threads = d.threads();
    let at_rest = d.pss_kb();
    // The first picks warm the allocator, the glyph cache and the keymap: the baseline is after two.
    colour_pick(&sway, &d, 1);
    colour_pick(&sway, &d, 2);
    std::thread::sleep(Duration::from_secs(1));
    let baseline = d.anonymous_kb();
    // The cost while open, the lens drawn.
    assert_eq!(launcher(&sway, &Request::Capture(CaptureVerb::Pick)), Reply::Done);
    assert!(d.wait_for_count("capture: picker shown", 3, DELAY), "{:?}", d.log());
    sway.hover(400, 300);
    std::thread::sleep(Duration::from_millis(500));
    let (open, open_shm) = d.pss_and_shm_kb();
    sway.click(400, 300, "button1");
    assert!(d.wait_for_count("capture: colour copied", 3, DELAY), "{:?}", d.log());
    for n in 4..=13 {
        colour_pick(&sway, &d, n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.anonymous_kb();
    eprintln!(
        "colour picker: PSS {at_rest} KB at rest, {open} KB open (+{} KB, of which shm {open_shm} KB); \
         anonymous {baseline} KB after 2 picks, {end} KB after 10 more; threads {} (before: {threads})",
        open.saturating_sub(at_rest),
        d.threads()
    );
    assert!(end <= baseline + 64, "10 picks grew the daemon's anonymous memory: {baseline} -> {end} KB");
    assert_eq!(d.threads(), threads, "no thread left by the picker");
    std::thread::sleep(Duration::from_secs(3));
    let (before, ticks) = (d.wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.wakeups().saturating_sub(before);
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon after a colour pick");
    eprintln!("wake-ups at rest after a colour pick (5 s): {delta}");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after the picker was used");
}

/// One capture through the socket, the n-th: a whole screen when `n` is odd, an area picked with a
/// drag when it is even; returns once its n-th ending is logged. The copy command is `cat` (its
/// output is discarded): nothing reaches a clipboard.
fn screen_capture_cycle(sway: &Sway, d: &Daemon, n: usize) {
    if n % 2 == 1 {
        assert_eq!(launcher(sway, &Request::Capture(CaptureVerb::Full)), Reply::Done);
    } else {
        assert_eq!(launcher(sway, &Request::Capture(CaptureVerb::Area)), Reply::Done);
        assert!(d.wait_for_count("capture: selector shown", n / 2, DELAY), "{:?}", d.log());
        sway.hover(60, 60);
        sway.drag((100, 100), (500, 400), false);
    }
    assert!(d.wait_for_count("capture: copied", n, DELAY), "{:?}", d.log());
}

/// The captures: the daemon's own anonymous memory is back within 64 KB after 10 more captures (the
/// frame, the image and the worker's arena are all gone with each), no thread is left, and nothing
/// wakes the loop at rest afterwards. The cost of a capture is printed for docs/measurements.md.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_screen_capture() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("capture-rest");
    let (sway, _hypr, d) = start_launcher("capture-rest", &bus, Some(AT_REST), &[], Some(&|_| "copy = [\"cat\"]\n".to_string()));
    std::thread::sleep(Duration::from_secs(2));
    sway.hover(50, 50);
    let threads = d.threads();
    let at_rest = d.pss_kb();
    let anonymous_at_rest = d.anonymous_kb();
    // The first captures warm the allocator, the glyph cache and the keymap: the baseline is after two.
    screen_capture_cycle(&sway, &d, 1);
    screen_capture_cycle(&sway, &d, 2);
    std::thread::sleep(Duration::from_secs(1));
    let baseline = d.anonymous_kb();
    for n in 3..=12 {
        screen_capture_cycle(&sway, &d, n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.anonymous_kb();
    eprintln!(
        "captures: PSS {at_rest} KB at rest; anonymous {anonymous_at_rest} KB before the first, {baseline} KB after 2, {end} KB after 10 more; \
         threads {} (before: {threads})",
        d.threads()
    );
    assert!(end <= baseline + 64, "10 captures grew the daemon's anonymous memory: {baseline} -> {end} KB");
    assert_eq!(d.threads(), threads, "no thread left by the captures");
    std::thread::sleep(Duration::from_secs(3));
    let (before, ticks) = (d.wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.wakeups().saturating_sub(before);
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon after a capture");
    eprintln!("wake-ups at rest after a capture (5 s): {delta}");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after captures were taken");
}

/// The fake recorder of the recording tests: records until SIGINT, then writes the file given after
/// `-f` and exits 0, as wf-recorder finishes its file. A shell cannot trap a signal ignored at its
/// start: it only gets SIGINT because the daemon resets dispositions before exec (`unblock_signals`).
/// Its own wake-ups (a sleep loop) are not the daemon's.
fn fake_recorder_script(runtime: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let path = runtime.join("bin/fake-record");
    std::fs::create_dir_all(runtime.join("bin")).unwrap();
    let body = "#!/bin/sh\n# Fake recorder of the memory tests.\nout=''; prev=''\nfor a in \"$@\"; do [ \"$prev\" = -f ] && out=$a; prev=$a; done\n\
trap 'printf frames > \"$out\"; exit 0' INT\nwhile :; do sleep 0.1; done\n";
    std::fs::write(&path, body).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// One recording through the socket, the n-th: started, then stopped once it runs; returns once its
/// n-th saved ending is logged.
fn recording_cycle(sway: &Sway, d: &Daemon, n: usize) {
    assert_eq!(launcher(sway, &Request::Capture(CaptureVerb::Record)), Reply::Done);
    assert!(d.wait_for_count("capture: recording started", n, DELAY), "{:?}", d.log());
    assert_eq!(launcher(sway, &Request::Capture(CaptureVerb::Stop)), Reply::Done);
    assert!(d.wait_for_count("capture: recording saved", n, DELAY), "{:?}", d.log());
}

/// The recording: while the recorder runs nothing wakes the daemon (its end is a pidfd on the loop,
/// readable only when it exits: no thread, no timer, no poll); afterwards the daemon's anonymous
/// memory is back within 64 KB after 10 more recordings, no thread is left, and nothing wakes it at
/// rest. The figures are printed for docs/measurements.md.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_recording() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("record-rest");
    let bar = format!("{AT_REST}[captures]\nrecord = [\"fake-record\", \"-g\", \"{{geometry}}\", \"-f\", \"{{out}}\"]\n");
    let (sway, _hypr, d) = start_launcher("record-rest", &bus, Some(&bar), &[], None);
    fake_recorder_script(&sway.runtime);
    std::thread::sleep(Duration::from_secs(2));
    let threads = d.threads();
    let at_rest = d.pss_kb();
    // The first recordings warm the allocator: the baseline is after two.
    recording_cycle(&sway, &d, 1);
    recording_cycle(&sway, &d, 2);
    std::thread::sleep(Duration::from_secs(1));
    let baseline = d.anonymous_kb();
    // While it records: the cost, and what wakes the daemon.
    assert_eq!(launcher(&sway, &Request::Capture(CaptureVerb::Record)), Reply::Done);
    assert!(d.wait_for_count("capture: recording started", 3, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    let recording = d.pss_kb();
    let (before, ticks) = (d.wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    let while_recording = d.wakeups().saturating_sub(before);
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon while it records");
    assert_eq!(d.threads(), threads, "no thread while it records");
    assert_eq!(launcher(&sway, &Request::Capture(CaptureVerb::Stop)), Reply::Done);
    assert!(d.wait_for_count("capture: recording saved", 3, DELAY), "{:?}", d.log());
    for n in 4..=13 {
        recording_cycle(&sway, &d, n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.anonymous_kb();
    eprintln!(
        "recording: PSS {at_rest} KB at rest, {recording} KB while recording (+{} KB); wake-ups while recording (5 s): \
         {while_recording}; anonymous {baseline} KB after 2 recordings, {end} KB after 10 more; threads {} (before: {threads})",
        recording.saturating_sub(at_rest),
        d.threads()
    );
    assert!(while_recording <= 4, "{while_recording} wake-ups in 5 s while the recorder ran");
    assert!(end <= baseline + 64, "10 recordings grew the daemon's anonymous memory: {baseline} -> {end} KB");
    assert_eq!(d.threads(), threads, "no thread left by the recordings");
    std::thread::sleep(Duration::from_secs(3));
    let (before, ticks) = (d.wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.wakeups().saturating_sub(before);
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon after a recording");
    eprintln!("wake-ups at rest after a recording (5 s): {delta}");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after recordings");
}
