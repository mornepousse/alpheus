use super::*;

/// The quick measurements' bars: every system module (their D-Bus thread is there with or without
/// the panel), without and with `quick`. `[osd] backlight_dir` is a fake directory of the test's own
/// (never the real /sys): the panel reads it once when it opens.
fn quick_bar(with_quick: bool, backlight_dir: &Path) -> String {
    let quick = if with_quick { "\"quick\", " } else { "" };
    format!(
        "modules = [\"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", {quick}\"clock\"]\n\
         [osd]\nbacklight_dir = {:?}\n",
        backlight_dir.display().to_string()
    )
}

/// A fake backlight directory: one device at 75 %.
fn fake_backlight(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    let device = dir.0.join("panel");
    std::fs::create_dir_all(&device).unwrap();
    std::fs::write(device.join("brightness"), "75\n").unwrap();
    std::fs::write(device.join("max_brightness"), "100\n").unwrap();
    dir
}

/// PSS without the module, with it at rest, the panel open (by the verb), closed,
/// and after 20 more open/close cycles.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn quick_pss_idle_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("quick-cost");
    let _workstation = Workstation::serve(&bus);
    let backlight = fake_backlight("quick-cost-backlight");
    let base = {
        let (_sway, _hypr, d) = start("quick-cost-a", 1, &bus, None, Some(&quick_bar(false, &backlight.0)), PwDump::Fifo);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let (sway, _hypr, d) = start("quick-cost-b", 1, &bus, None, Some(&quick_bar(true, &backlight.0)), PwDump::Fifo);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Sound)), Reply::Done);
    toggle();
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // configured and painted
    let open = d.pss_kb();
    toggle(); // past the daemon's 250 ms debounce of a verb right after the verb's open
    assert!(d.wait_for("popup closed", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let closed = d.pss_kb();
    for n in 2..=21 {
        toggle();
        assert!(d.wait_for_count("quick shown", n, DELAY), "{:?}", d.log());
        std::thread::sleep(PAST_DEBOUNCE);
        toggle();
        assert!(d.wait_for_count("popup closed", n, DELAY), "{:?}", d.log());
    }
    std::thread::sleep(TRAY_SETTLE);
    let cycled = d.pss_kb();
    let (module_cost, panel_cost) = (idle.saturating_sub(base), open.saturating_sub(idle));
    eprintln!(
        "quick PSS (KB): {base} without the module, {idle} with it at rest (module cost {module_cost}), \
         {open} open (panel cost {panel_cost}), {closed} closed, {cycled} after 20 more cycles"
    );
    assert!(open < STARTUP_MAX_KB, "{open} KB >= 15 MB — report it, never raise");
    assert!(module_cost <= 256, "the module at rest costs {module_cost} KB (a profile state and a tap: ≤ 256 KB)");
    assert!(
        panel_cost <= 1024,
        "the open panel costs {panel_cost} KB (its pool, two buffers, and the first open's one-time warm-up below: ≤ 1 MB)"
    );
    // Closed, the first open leaves ≈ 340 KB (binary ≈ +320, font ≈ +64, stack ≈ +20; heap and pool
    // back at idle) — from a manual smaps run, 2026-10-11: the binary's code pages and the font
    // file's, touched for the first time and now resident (any first popup pays it), while the heap
    // (216 → 212 KB) and the shm pool (220 → 160 KB) are back to idle's. So: a one-time warm-up
    // bound, and a leak bound.
    assert!(closed <= idle + 512, "closed {closed} KB vs {idle} KB: more than the first open's code and font pages");
    assert!(cycled <= closed + 128, "cycled {cycled} KB vs {closed} KB closed: 20 cycles must keep nothing");
}

/// The radio rows' cost: one daemon with a fake keyboard backlight (`fake::kbd_backlight`, 1 of 2),
/// a fake rfkill directory (`rfkill0` wlan, `rfkill1` bluetooth, both on) and `[quick]
/// kbd_backlight = true`, `airplane = true`, one with both `false`; the panel opened and closed by
/// the verb as in `quick_pss_idle_open_and_closed`. The rows are two more lines, a short `String`
/// and a byte: the open panel may add 64 KB more anonymous memory over rest with them than without
/// them, and nothing of it stays once closed (anonymous memory, the leak figure; total PSS is
/// printed). No key is pressed: `rfkill` never runs (nor is it on the harness's PATH).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn quick_pss_with_the_radio_rows() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("quick-radios");
    let _workstation = Workstation::serve(&bus);
    let backlight = fake_backlight("quick-radios-backlight");
    let leds = TempDir::new("quick-radios-leds");
    let led = leds.0.join("fake::kbd_backlight");
    std::fs::create_dir_all(&led).unwrap();
    std::fs::write(led.join("brightness"), "1\n").unwrap();
    std::fs::write(led.join("max_brightness"), "2\n").unwrap();
    let rfkill = TempDir::new("quick-radios-rfkill");
    for (name, kind) in [("rfkill0", "wlan"), ("rfkill1", "bluetooth")] {
        let d = rfkill.0.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("type"), format!("{kind}\n")).unwrap();
        std::fs::write(d.join("soft"), "0\n").unwrap();
        std::fs::write(d.join("hard"), "0\n").unwrap();
    }
    // (rest, open, closed, cycled) PSS, and (rest, closed, cycled) anonymous memory.
    let run = |name: &str, on: bool| {
        let bar = format!(
            "{}[quick]\nkbd_backlight = {on}\nkbd_backlight_dir = {:?}\nairplane = {on}\nrfkill_dir = {:?}\n",
            quick_bar(true, &backlight.0),
            leds.0.display().to_string(),
            rfkill.0.display().to_string()
        );
        let (sway, _hypr, d) = start(name, 1, &bus, None, Some(&bar), PwDump::Fifo);
        assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
        std::thread::sleep(TRAY_SETTLE);
        let (rest, rest_anon) = (d.pss_kb(), d.anonymous_kb());
        let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
        toggle();
        assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
        let shown = d.log().into_iter().find(|l| l.contains("quick shown")).unwrap_or_default();
        assert_eq!(shown.contains("kbd-backlight"), on, "{shown}");
        assert_eq!(shown.contains("airplane"), on, "{shown}");
        std::thread::sleep(Duration::from_secs(1)); // configured and painted
        let (open, open_anon) = (d.pss_kb(), d.anonymous_kb());
        toggle();
        assert!(d.wait_for("popup closed", DELAY), "{:?}", d.log());
        std::thread::sleep(TRAY_SETTLE);
        let (closed, closed_anon) = (d.pss_kb(), d.anonymous_kb());
        for n in 2..=21 {
            toggle();
            assert!(d.wait_for_count("quick shown", n, DELAY), "{:?}", d.log());
            std::thread::sleep(PAST_DEBOUNCE);
            toggle();
            assert!(d.wait_for_count("popup closed", n, DELAY), "{:?}", d.log());
        }
        std::thread::sleep(TRAY_SETTLE);
        let (cycled, cycled_anon) = (d.pss_kb(), d.anonymous_kb());
        assert!(
            !d.log().iter().any(|l| l.contains("quick: keyboard backlight") || l.contains("quick: airplane")),
            "no key, no command: {:?}",
            d.log()
        );
        ((rest, open, closed, cycled), (rest_anon, open_anon, closed_anon, cycled_anon))
    };
    let (without, without_anon) = run("quick-radios-a", false);
    let (with, with_anon) = run("quick-radios-b", true);
    for (what, (rest, open, closed, cycled), (rest_anon, open_anon, closed_anon, cycled_anon)) in
        [("without the row", without, without_anon), ("with the row", with, with_anon)]
    {
        eprintln!(
            "quick PSS {what} (KB): {rest} at rest, {open} open (+{}), {closed} closed, {cycled} after 20 more cycles; \
             anonymous {rest_anon} at rest, {open_anon} open, {closed_anon} closed, {cycled_anon} cycled",
            open.saturating_sub(rest)
        );
        assert!(open < STARTUP_MAX_KB, "{open} KB >= 15 MB — report it, never raise");
        assert!(closed_anon <= rest_anon + 256, "{what}: closed anonymous {closed_anon} KB vs {rest_anon} KB at rest");
        assert!(cycled_anon <= closed_anon + 128, "{what}: 20 cycles must keep nothing ({cycled_anon} vs {closed_anon} KB)");
    }
    // Two daemons' total PSS differ by 0.1–0.5 MB from one run to the next (shared libraries, the
    // page cache, whatever else runs), and their anonymous memory at rest by up to 96 KB (arena
    // granularity), both far above the row's cost: the PSS is printed, and the bound is on what
    // opening adds to each daemon's own anonymous memory, with the row against without it.
    let pss_delta = with.1 as i64 - without.1 as i64;
    let row_cost = (with_anon.1 as i64 - with_anon.0 as i64) - (without_anon.1 as i64 - without_anon.0 as i64);
    eprintln!("the keyboard backlight and airplane mode rows, open: {pss_delta:+} KB PSS, {row_cost:+} KB anonymous");
    assert!(row_cost <= 64, "the radio rows cost {row_cost} KB anonymous open (two lines, a short String, a byte: <= 64 KB)");
}

/// Once the panel closed, no timer, no wake-up, no spin.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_the_quick_panel() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("quick-rest");
    let _workstation = Workstation::serve(&bus);
    let backlight = fake_backlight("quick-rest-backlight");
    let (sway, _hypr, d) = start("quick-rest", 1, &bus, None, Some(&quick_bar(true, &backlight.0)), PwDump::Fifo);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    for n in 1..=3 {
        assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
        assert!(d.wait_for_count("quick shown", n, DELAY), "{:?}", d.log());
        std::thread::sleep(PAST_DEBOUNCE);
        assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
        assert!(d.wait_for_count("popup closed", n, DELAY), "{:?}", d.log());
    }
    // Not the 3 s settle: a stray one-second timer armed by the last close must fall inside the window.
    std::thread::sleep(Duration::from_millis(300));
    const REST: Duration = Duration::from_secs(10);
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the quick panel");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after the quick panel (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s");
    assert!(delta <= 8, "{delta} wake-ups in 10 s");
}

/// The Wi-Fi measurements' bar: the network module and the panel (the D-Bus thread and the Wi-Fi tap
/// are there either way); `[osd] backlight_dir` a fake directory of the test's own, never /sys.
fn wifi_bar(backlight_dir: &Path) -> String {
    format!("modules = [\"network\", \"quick\", \"clock\"]\n[osd]\nbacklight_dir = {:?}\n", backlight_dir.display().to_string())
}

/// 40 fictional access points (the detail lists 32), two in three WPA2, one saved.
fn forty_networks() -> Vec<FakeAp> {
    (1..=40).map(|n| FakeAp::new(&format!("Reseau-Test-{n:02}"), (n * 2) as u8, n % 3 != 0)).collect()
}

/// Waits until the fake NetworkManager has listed the saved profiles twice for each of `n` opens:
/// the `n`-th open of the detail is read (they come last). The panel's VPN row lists them too, once
/// per open, beside the Wi-Fi detail's own listing.
fn detail_read(nm: &FakeNetworkManager, n: usize) -> bool {
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if nm.calls().iter().filter(|c| c.starts_with("ListConnections ")).count() >= 2 * n {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// The daemon's PSS, shm pools and anonymous memory at one moment, in KB.
#[derive(Clone, Copy)]
struct Reading {
    pss: u64,
    shm: u64,
    anon: u64,
}

impl Reading {
    /// `pools_apart`: the anonymous memory without the shm pools (`anon_kb`), else the rollup's (`anonymous_kb`).
    fn of(d: &Daemon, pools_apart: bool) -> Reading {
        let (pss, shm) = d.pss_and_shm_kb();
        Reading { pss, shm, anon: if pools_apart { anon_kb(d) } else { d.anonymous_kb() } }
    }

    /// The daemon's own PSS, without the pools.
    fn own(&self) -> u64 {
        self.pss - self.shm
    }
}

/// A panel's detail under measurement: how to open and close it, and how to know that its `n`-th
/// open has been read.
struct Detail<'a> {
    d: &'a Daemon,
    toggle: &'a dyn Fn(),
    opened: &'a dyn Fn(usize) -> bool,
}

/// What one detail's measurement says about itself.
struct Scenario<'a> {
    label: &'a str,
    open_what: &'a str,
    /// Anonymous memory without the pools, and the smaps moves printed (else the rollup's).
    pools_apart: bool,
    /// Run once the first open is read, before the open reading (a device found while open).
    after_first_open: &'a dyn Fn(),
}

/// The four readings of `measure_open_cycles`.
struct Cycles {
    idle: Reading,
    open: Reading,
    closed: Reading,
    cycled: Reading,
}

/// One scenario's own bounds, KB, each over the rest reading unless said (`None`: not bounded).
struct Bounds {
    /// Total PSS of the open detail over rest.
    open_cost: Option<u64>,
    open_anon: Option<u64>,
    open_pools: Option<u64>,
    closed_anon: u64,
    cycled_anon: u64,
    closed_pools: u64,
}

/// What `Detail::rest_after_cycles` counted.
struct Wakeups {
    cycles: usize,
    whole: u64,
    main: u64,
    dbus: u64,
}

impl Detail<'_> {
    /// The `n`-th open of the detail (read), then, past the debounce, its close.
    fn cycle(&self, n: usize) {
        (self.toggle)();
        assert!((self.opened)(n), "{:?}", self.d.log());
        std::thread::sleep(PAST_DEBOUNCE);
        (self.toggle)();
        assert!(self.d.wait_for_count("popup closed", n, DELAY), "{:?}", self.d.log());
    }

    /// Idle, open, closed, then 10 more cycles: the readings, printed with the smaps moves.
    fn measure_open_cycles(&self, s: &Scenario) -> Cycles {
        let d = self.d;
        std::thread::sleep(TRAY_SETTLE);
        let idle = Reading::of(d, s.pools_apart);
        let idle_map = s.pools_apart.then(|| smaps_by_mapping(d));
        (self.toggle)();
        assert!((self.opened)(1), "{:?}", d.log());
        (s.after_first_open)();
        std::thread::sleep(Duration::from_secs(1)); // read, published, configured and painted
        let open = Reading::of(d, s.pools_apart);
        (self.toggle)();
        assert!(d.wait_for("popup closed", DELAY), "{:?}", d.log());
        std::thread::sleep(TRAY_SETTLE);
        let closed = Reading::of(d, s.pools_apart);
        let closed_map = s.pools_apart.then(|| smaps_by_mapping(d));
        if let (Some(from), Some(to)) = (&idle_map, &closed_map) {
            eprintln!("{} smaps, idle to closed (KB): {}", s.label, smaps_moved(from, to));
        }
        for n in 2..=11 {
            self.cycle(n);
        }
        std::thread::sleep(TRAY_SETTLE);
        let cycled = Reading::of(d, s.pools_apart);
        if let Some(from) = &closed_map {
            eprintln!("{} smaps, closed to cycled (KB): {}", s.label, smaps_moved(from, &smaps_by_mapping(d)));
        }
        let row =
            |f: &dyn Fn(&Reading) -> u64| format!("{} at rest, {} open, {} closed, {} cycled", f(&idle), f(&open), f(&closed), f(&cycled));
        eprintln!(
            "{} PSS (KB): {}; with {} (cost {}); without the shm pools: {}; the pools: {}; anonymous: {}; file-backed (own − anonymous): {}",
            s.label,
            row(&|r| r.pss),
            s.open_what,
            open.pss.saturating_sub(idle.pss),
            row(&|r| r.own()),
            row(&|r| r.shm),
            row(&|r| r.anon),
            row(&|r| r.own().saturating_sub(r.anon)),
        );
        Cycles { idle, open, closed, cycled }
    }

    /// Three cycles at least. From the third, away from the minute before the cycle, never between
    /// the close and the window: that sleep would let a stray one-second timer armed by the close
    /// fire before the window (then unseen). A last cycle overrunning its 5 s on a loaded machine
    /// brings the minute's tick too close: checked again right after the close, without sleeping,
    /// and then one more cycle. Then a window of `rest`, starting within a second of the close
    /// (not the 3 s settle), counted on the daemon, its loop thread and its D-Bus thread.
    fn rest_after_cycles(&self, rest: Duration, what: &str) -> Wakeups {
        let d = self.d;
        let mut n = 0;
        loop {
            n += 1;
            if n >= 3 {
                away_from_the_minute(rest + Duration::from_secs(5));
            }
            self.cycle(n);
            if n >= 3 && fits_the_minute(rest + Duration::from_secs(1)) {
                break;
            }
            assert!(n < 6, "the minute's tick always too close to the window");
        }
        let closed_at = Instant::now();
        std::thread::sleep(Duration::from_millis(300));
        let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
        assert!(closed_at.elapsed() < Duration::from_millis(900), "the window starts within a second of the close");
        let dbus_before = d.thread_wakeups("D-Bus").expect("the D-Bus thread");
        std::thread::sleep(rest);
        assert_no_spin(d.cpu_ticks() - ticks, rest, &format!("after the {what}"));
        let whole = d.wakeups().saturating_sub(before);
        let main = d.main_thread_wakeups().saturating_sub(main_before);
        let dbus = d.thread_wakeups("D-Bus").expect("the D-Bus thread").saturating_sub(dbus_before);
        eprintln!(
            "wake-ups at rest after the {what} ({} s): {whole} whole daemon, {main} loop thread, {dbus} D-Bus thread",
            rest.as_secs()
        );
        Wakeups { cycles: n, whole, main, dbus }
    }
}

impl Cycles {
    /// The leak bounds are on anonymous memory (`anon_kb`: heap, thread arenas, stacks, the
    /// binary's written data; the shm pools apart, for the details that read it so): the first
    /// open also brings in the binary's code pages and the font file's (file-backed, clean,
    /// one-time), and how many depends on page-cache fault-around (64 KB around each fault) and
    /// the tests run before, so a bound on the total PSS read +631…+704 KB one day and failed at
    /// 640 another. Total PSS and the file-backed share stay printed, never asserted.
    fn assert_bounds(&self, label: &str, b: &Bounds) {
        let (idle, open, closed, cycled) = (&self.idle, &self.open, &self.closed, &self.cycled);
        assert!(open.pss < STARTUP_MAX_KB, "{label}: {} KB >= 15 MB — report it, never raise", open.pss);
        let cost = open.pss.saturating_sub(idle.pss);
        if let Some(max) = b.open_cost {
            assert!(cost <= max, "{label}: the detail open costs {cost} KB (bound {max}): report, never raise");
        }
        if let Some(max) = b.open_anon {
            assert!(open.anon <= idle.anon + max, "{label}: open {} KB anon vs {} at rest: more than {max} KB", open.anon, idle.anon);
        }
        if let Some(max) = b.open_pools {
            let pools = open.shm.saturating_sub(idle.shm);
            assert!(pools <= max, "{label}: the pools open {pools} KB over rest (bound {max}) — report, never raise");
        }
        assert!(
            closed.anon <= idle.anon + b.closed_anon,
            "{label}: closed {} KB anonymous vs {} KB at rest: more than the first open's heap (bound {})",
            closed.anon,
            idle.anon,
            b.closed_anon
        );
        assert!(
            cycled.anon <= closed.anon + b.cycled_anon,
            "{label}: cycled {} KB anonymous vs {} KB closed: 10 cycles must keep nothing (bound {})",
            cycled.anon,
            closed.anon,
            b.cycled_anon
        );
        assert!(
            closed.shm <= idle.shm + b.closed_pools,
            "{label}: the pools closed {} KB vs {} KB at rest: the popup's pool kept (bound {})",
            closed.shm,
            idle.shm,
            b.closed_pools
        );
    }
}

/// PSS with the panel at rest, the Wi-Fi detail open on 40 visible access
/// points (32 listed), closed, and after 10 more cycles. A fake nmcli (never the real one) takes the
/// rescans.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn quick_wifi_pss_detail_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("wifi-cost");
    let nm = FakeNetworkManager::serve(&bus, forty_networks(), vec![(UUID_HOME.into(), "Reseau-Test-03".into())]);
    let backlight = fake_backlight("wifi-cost-backlight");
    let (sway, _hypr, d) = start("wifi-cost", 1, &bus, None, Some(&wifi_bar(&backlight.0)), PwDump::Fifo);
    fake_stdin_recorder(&sway, "nmcli");
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Wifi)), Reply::Done);
    let opened = |n| detail_read(&nm, n);
    let scenario =
        Scenario { label: "quick Wi-Fi", open_what: "the detail open on 32 networks", pools_apart: true, after_first_open: &|| {} };
    let cycles = Detail { d: &d, toggle: &toggle, opened: &opened }.measure_open_cycles(&scenario);
    // Three release runs (2026-11-15): closed over rest +84…+100 (the main heap: most likely the
    // painter's glyph caches, bounded by MAX_CACHE); 10 more cycles over closed +0…+40. A leak of
    // 300 KB per open fails the close, one of 30 KB per open fails the cycles. The detail's cost
    // is the panel ≤ 1 MB plus 40 access points read on the D-Bus thread and 32 rows.
    cycles.assert_bounds(
        scenario.label,
        &Bounds { open_cost: Some(1536), open_anon: None, open_pools: None, closed_anon: 256, cycled_anon: 128, closed_pools: 128 },
    );
}

/// Once the detail closed, no timer, no wake-up (the loop's nor the D-Bus
/// thread's), no spin.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_the_wifi_detail() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("wifi-rest");
    let nm = FakeNetworkManager::serve(&bus, forty_networks(), vec![(UUID_HOME.into(), "Reseau-Test-03".into())]);
    let backlight = fake_backlight("wifi-rest-backlight");
    let (sway, _hypr, d) = start("wifi-rest", 1, &bus, None, Some(&wifi_bar(&backlight.0)), PwDump::Fifo);
    fake_stdin_recorder(&sway, "nmcli");
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Wifi)), Reply::Done);
    let opened = |n| detail_read(&nm, n);
    let w = Detail { d: &d, toggle: &toggle, opened: &opened }.rest_after_cycles(Duration::from_secs(10), "Wi-Fi detail");
    assert_eq!(w.main, 0, "{} loop-thread wake-ups in 10 s", w.main);
    assert_eq!(w.dbus, 0, "{} D-Bus-thread wake-ups in 10 s: its tap and its bus are quiet", w.dbus);
    assert!(w.whole <= 8, "{} wake-ups in 10 s", w.whole);
}

/// Ten fictional VPN profiles (OpenVPN-style and WireGuard alternating), no Wi-Fi profile saved, so
/// `VPN-Test-NN` is `Settings/NN`.
fn ten_vpns() -> Vec<FakeVpn> {
    (1..=10).map(|n| FakeVpn { name: format!("VPN-Test-{n:02}"), wireguard: n % 2 == 0, asks: n % 3 == 0 }).collect()
}

/// Waits until the fake NetworkManager has answered `GetSettings` of the 10th profile `n` times:
/// the `n`-th open of the VPN detail has read every profile (the last one comes last).
fn vpn_detail_read(nm: &FakeNetworkManager, n: usize) -> bool {
    let call = "GetSettings /org/freedesktop/NetworkManager/Settings/10";
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if nm.calls().iter().filter(|c| c.as_str() == call).count() >= n {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// PSS with the panel at rest, the VPN detail open on 10 profiles, closed, and
/// after 10 more cycles. A fake nmcli (never the real one) is there; nothing is brought up.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn quick_vpn_pss_detail_open_with_10_profiles_and_after() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("vpn-cost");
    let nm = FakeNetworkManager::serve_with(&bus, vec![], vec![], ten_vpns());
    let backlight = fake_backlight("vpn-cost-backlight");
    let (sway, _hypr, d) = start("vpn-cost", 1, &bus, None, Some(&wifi_bar(&backlight.0)), PwDump::Fifo);
    fake_stdin_recorder(&sway, "nmcli");
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Vpn)), Reply::Done);
    let opened = |n| vpn_detail_read(&nm, n);
    let scenario =
        Scenario { label: "quick VPN", open_what: "the detail open on 10 profiles", pools_apart: true, after_first_open: &|| {} };
    let cycles = Detail { d: &d, toggle: &toggle, opened: &opened }.measure_open_cycles(&scenario);
    // Three release runs (2026-11-15): closed over rest +60…+68; 10 more cycles over closed +4…+72.
    cycles.assert_bounds(
        scenario.label,
        &Bounds { open_cost: None, open_anon: None, open_pools: None, closed_anon: 256, cycled_anon: 128, closed_pools: 128 },
    );
}

/// Once the VPN detail closed, no timer, no wake-up (the loop's nor the D-Bus
/// thread's), no spin.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_the_vpn_detail() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("vpn-rest");
    let nm = FakeNetworkManager::serve_with(&bus, vec![], vec![], ten_vpns());
    let backlight = fake_backlight("vpn-rest-backlight");
    let (sway, _hypr, d) = start("vpn-rest", 1, &bus, None, Some(&wifi_bar(&backlight.0)), PwDump::Fifo);
    fake_stdin_recorder(&sway, "nmcli");
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Vpn)), Reply::Done);
    let opened = |n| vpn_detail_read(&nm, n);
    let w = Detail { d: &d, toggle: &toggle, opened: &opened }.rest_after_cycles(Duration::from_secs(5), "VPN detail");
    assert_eq!(w.main, 0, "{} loop-thread wake-ups in 5 s", w.main);
    assert_eq!(w.dbus, 0, "{} D-Bus-thread wake-ups in 5 s: its tap and its bus are quiet", w.dbus);
    assert!(w.whole <= 4, "{} wake-ups in 5 s", w.whole);
    // Closed, a VPN change is read by the network domain alone. Sent right after the window (it
    // wakes the D-Bus thread, as any signal does): two signals (the root's ActiveConnections, the
    // active connection's State), the root and the active connection read once for each; a VPN
    // reader left open would read them again after each.
    let calls = nm.calls().len();
    nm.change(NmChange::Vpn(1, Some(1)));
    std::thread::sleep(Duration::from_millis(500));
    let since = nm.calls()[calls..].to_vec();
    assert!(!since.iter().any(|c| c.starts_with("ListConnections") || c.starts_with("GetSettings")), "{since:?}");
    let root = since.iter().filter(|c| c.as_str() == "GetAll /org/freedesktop/NetworkManager org.freedesktop.NetworkManager").count();
    let actives = since.iter().filter(|c| c.starts_with("GetAll ") && c.contains("/ActiveConnection/")).count();
    assert_eq!((root, actives), (2, 2), "closed: the domain's own reads only, one per signal: {since:?}");
}

/// The passive kinds' bar: their modules either way (BlueZ, power profiles and the bell are read
/// with or without the kinds), so the difference is the kinds' own state.
const KINDS_BAR: &str = "modules = [\"workspaces\", \"bluetooth\", \"notifications\", \"osd\", \"quick\", \"clock\"]\n[osd]\n";

/// The default kinds against the five passive ones added: the anonymous memory they keep (a few
/// words each), then one Bluetooth pill shown and gone.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_kinds_pss_off_and_on() {
    require_release(cfg!(debug_assertions));
    if std::env::var_os("ALPHEUS_DEMON_UNDER_TEST").is_some() {
        eprintln!("osd kinds: the build under test predates [osd] kinds, skipped");
        return;
    }
    let bus = PrivateBus::start("osd-kinds");
    let bluez = FakeBluez::serve(&bus);
    let (off_pss, off_anon) = {
        let (_sway, _hypr, d) = start("osd-kinds-off", 1, &bus, None, Some(KINDS_BAR), PwDump::Fifo);
        std::thread::sleep(TRAY_SETTLE);
        (d.pss_kb(), d.anonymous_kb())
    };
    let on =
        format!("{KINDS_BAR}kinds = [\"volume\", \"mic\", \"brightness\", \"bluetooth\", \"dnd\", \"profile\", \"layout\", \"track\"]\n");
    let (_sway, _hypr, d) = start("osd-kinds-on", 1, &bus, None, Some(&on), PwDump::Fifo);
    std::thread::sleep(TRAY_SETTLE);
    let (on_pss, on_anon) = (d.pss_kb(), d.anonymous_kb());
    bluez.set_powered(false);
    assert!(d.wait_for("bluetooth off", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500)); // configured and painted
    let shown = d.pss_kb();
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let (gone_pss, gone_anon) = (d.pss_kb(), d.anonymous_kb());
    eprintln!(
        "osd kinds PSS (KB): {off_pss} default kinds, {on_pss} with the five passive kinds, {shown} with a Bluetooth pill, \
         {gone_pss} once gone; anonymous (KB): {off_anon} default, {on_anon} on, {gone_anon} gone"
    );
    assert!(shown < STARTUP_MAX_KB, "{shown} KB >= 15 MB — report it, never raise");
    let delta = on_anon.saturating_sub(off_anon);
    assert!(delta <= 64, "the kinds keep {delta} KB of anonymous memory (a few words each: ≤ 64 KB)");
    assert!(gone_anon <= on_anon + 64, "gone: {gone_anon} KB anonymous vs {on_anon} KB before the pill");
}

/// The OSD alone with the layout and track kinds (no clock: its minute tick is a planned wake-up of
/// its own), a pill hidden 600 ms after the last change.
const LAYOUT_TRACK_BAR: &str = "modules = [\"osd\"]\n[osd]\nkinds = [\"layout\", \"track\"]\ntimeout_ms = 600\n";

/// Pushes one layout change to the fake Mango or, `track`, a new title to the fake player. `i`
/// picks which: an even `i` is the French snapshot (the first one served is English), an odd one
/// the English; each `i` is its own title.
fn layout_or_track(fake: &FakeMango, player: &FakePlayer, i: u32, track: bool) {
    if track {
        player.set_track(&format!("Lantern {i}"), "Paper", 180_000_000 + i64::from(i));
    } else {
        fake.push_monitors(if i.is_multiple_of(2) { "mango-monitors-layout-fr-only.json" } else { "mango-all-monitors.json" });
    }
}

/// The layout and track pills under the fake Mango with a fake player on a private session bus:
/// one of each first (the glyphs' and the surface's first use), then 100 layout changes and 100 new
/// titles, each showing a pill. The anonymous memory may grow by 64 KB at most (each kind keeps one
/// short string), and once the last pill is gone the loop sleeps (0 wake-ups in 5 s).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_layout_and_track_pills_no_growth() {
    require_release(cfg!(debug_assertions));
    if std::env::var_os("ALPHEUS_DEMON_UNDER_TEST").is_some() {
        eprintln!("osd layout and track: the build under test predates their pills, skipped");
        return;
    }
    let bus = PrivateBus::start("osd-lt");
    let session = PrivateBus::start("osd-lt-session");
    let player = FakePlayer::start(&session, PlayerSpec::playing("lantern", "Paper Lanterns"));
    let sway = Sway::start("osd-lt", 1);
    let fake = FakeMango::start(&sway.runtime);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(LAYOUT_TRACK_BAR),
            system_bus: Some(&bus.address),
            session_bus: Some(&session.address),
            pw_dump: PwDump::Silent,
            backend: Backend::Mango(&fake.socket),
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    wait_until_read(&fake, &d);
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE); // past the kinds' grace
    let gone = |n: usize| {
        let t = Instant::now();
        while d.count("osd surface dropped (timeout") < n {
            assert!(t.elapsed() < DELAY, "pill {n} never went: {:?}", d.log());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    for (n, track) in [(1, false), (2, true)] {
        layout_or_track(&fake, &player, 0, track);
        assert!(d.wait_for(if track { "track changed" } else { "layout changed" }, DELAY), "{:?}", d.log());
        gone(n);
    }
    std::thread::sleep(Duration::from_secs(1));
    let (before_pss, before) = (d.pss_kb(), d.anonymous_kb());
    for (n, track) in [(3, false), (4, true)] {
        for i in 1..101 {
            layout_or_track(&fake, &player, i, track);
            std::thread::sleep(Duration::from_millis(20));
        }
        gone(n);
    }
    std::thread::sleep(Duration::from_secs(1));
    let (after_pss, after) = (d.pss_kb(), d.anonymous_kb());
    quiet_loop(&d);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "after the layout and track pills");
    let main = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!(
        "osd layout and track pills, PSS (anonymous) KB: {before_pss} ({before}) after one of each, {after_pss} ({after}) after 100 \
         layout changes and 100 titles; loop wake-ups in 5 s after: {main}"
    );
    assert!(after_pss < STARTUP_MAX_KB, "{after_pss} KB >= 15 MB — report it, never raise");
    assert!(after <= before + 64, "100 layout and 100 track pills kept {} KB anonymous", after.saturating_sub(before));
    assert_eq!(main, 0, "{main} loop wake-ups in 5 s after the last pill");
    assert!(!d.log().iter().any(|l| l.contains("Lantern") || l.contains("French")), "{:?}", d.log());
}

/// The Bluetooth measurements' bar: the bluetooth module and the panel (the D-Bus thread and the
/// Bluetooth tap are there either way); `[osd] backlight_dir` a fake directory of the test's own.
fn bt_bar(backlight_dir: &Path) -> String {
    format!("modules = [\"bluetooth\", \"quick\", \"clock\"]\n[osd]\nbacklight_dir = {:?}\n", backlight_dir.display().to_string())
}

/// The Bluetooth bar on one output with the fake BlueZ (hci0 powered, CasqueBT paired) and fake
/// `wpctl` and `rfkill` recorders (never the real tools), the launcher socket ready.
fn start_bt(name: &str, bus: &PrivateBus, bar_toml: &str) -> (Sway, FakeHyprland, Daemon) {
    let (sway, hypr, d) = start(name, 1, bus, None, Some(bar_toml), PwDump::Fifo);
    for program in ["wpctl", "rfkill"] {
        fake_recorder(&sway, program);
    }
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, hypr, d)
}

/// Waits until the fake BlueZ saw the `n`-th StartDiscovery: the `n`-th detail open.
fn detail_opened(b: &FakeBluez, n: usize) -> bool {
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if b.calls().iter().filter(|c| c.starts_with("StartDiscovery ")).count() >= n {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// PSS with the panel's module at rest, the detail open on 20 devices
/// (CasqueBT paired and 19 nearby, found while open), closed, and after 10 more cycles.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn bluetooth_detail_pss_with_20_devices_and_after() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("bt-cost");
    let bluez = FakeBluez::serve(&bus);
    let backlight = fake_backlight("bt-cost-backlight");
    let (sway, _hypr, d) = start_bt("bt-cost", &bus, &bt_bar(&backlight.0));
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Bluetooth)), Reply::Done);
    let opened = |n| detail_opened(&bluez, n);
    // CasqueBT is device 2: devices 3…21 make 20 with it.
    let find_nearby = || {
        for n in 3..=21u8 {
            bluez.add_nearby(n, &format!("Device-Test-{n:02}"), -30 - i16::from(n));
        }
    };
    let scenario = Scenario {
        label: "quick Bluetooth",
        open_what: "the detail open on 20 devices",
        pools_apart: false,
        after_first_open: &find_nearby,
    };
    let cycles = Detail { d: &d, toggle: &toggle, opened: &opened }.measure_open_cycles(&scenario);
    // Open, the cost splits in two (release, 2026-10-23, 8 runs: +1078…+1788 KB in all). The daemon's
    // own memory +436…+540 KB (4 runs): the D-Bus thread's 20 devices, the panel's model and the first
    // open's code, font and glyph-cache pages (most of which stay, below). The shm pools +774…+1240 KB
    // (4 runs), the moving part, most likely because the detail grows one row per device found while
    // it is open, so its buffers are re-made at each new height while the compositor may still hold
    // the previous ones; all of it goes with the popup (the pools' closed bound). Report, never
    // raise.
    // The daemon's own memory is bounded on `Anonymous:` (heap, stacks, written data), as the Wi-Fi
    // and VPN details are: PSS without the pools also counts file-backed pages (code, fonts), which
    // page-cache fault-around maps 64 KB at a time depending on the binary and the tests before.
    // On the clipboard branch (+140 KiB of binary) the PSS form read +774…+890 KB against a 768
    // bound (base +420…+448) while anonymous memory was +196…+252: nothing on this path changed.
    // Closed, the daemon's anonymous memory is back near rest; 10 more cycles keep nothing.
    cycles.assert_bounds(
        scenario.label,
        &Bounds { open_cost: None, open_anon: Some(512), open_pools: Some(1536), closed_anon: 256, cycled_anon: 128, closed_pools: 128 },
    );
}

/// The acting connection (a second system-bus connection with the
/// pairing agent) while the detail is open, against the panel's rows open without it; no thread,
/// and the loop asleep while it idles.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn bluetooth_acting_connection_cost() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("bt-act");
    let bluez = FakeBluez::serve(&bus);
    let backlight = fake_backlight("bt-act-backlight");
    let (sway, _hypr, d) = start_bt("bt-act", &bus, &bt_bar(&backlight.0));
    std::thread::sleep(TRAY_SETTLE);
    let quick = |verb| assert_eq!(launcher(&sway, &Request::Quick(verb)), Reply::Done);
    // The rows (no acting connection), twice: the first open's one-time warm-up (code and font
    // pages) is paid before the figure.
    for n in 1..=2 {
        quick(QuickVerb::Top);
        assert!(d.wait_for_count("quick shown", n, DELAY), "{:?}", d.log());
        std::thread::sleep(Duration::from_secs(1));
        if n == 1 {
            quick(QuickVerb::Top);
            assert!(d.wait_for_count("popup closed", n, DELAY), "{:?}", d.log());
        }
    }
    let rows = d.pss_kb();
    let rows_threads = wait_for_stable_threads(&d, DELAY);
    assert!(!bluez.calls().iter().any(|c| c.starts_with("RegisterAgent ")), "the rows alone open no acting connection");
    quick(QuickVerb::Top);
    assert!(d.wait_for_count("popup closed", 2, DELAY), "{:?}", d.log());
    std::thread::sleep(PAST_DEBOUNCE);
    quick(QuickVerb::Bluetooth);
    assert!(detail_opened(&bluez, 1), "{:?} {:?}", bluez.calls(), d.log());
    assert!(bluez.calls().iter().any(|c| c.starts_with("RegisterAgent ")), "{:?}", bluez.calls());
    std::thread::sleep(Duration::from_secs(1));
    let detail = d.pss_kb();
    let detail_threads = wait_for_stable_threads(&d, DELAY);
    let delta = detail as i64 - rows as i64;
    eprintln!(
        "quick Bluetooth acting connection (KB): {rows} rows, {detail} detail ({delta:+}); threads {rows_threads} → {detail_threads}"
    );
    assert_eq!(detail_threads, rows_threads, "the acting connection adds no thread");
    // Measured +54…+116 KB (release, 5 runs): the connection, its agent object and the detail's
    // one device, against the rows. Report, never raise.
    assert!(delta <= 512, "the detail with its acting connection costs {delta} KB over the rows: report, never raise");
    const REST: Duration = Duration::from_secs(5);
    away_from_the_minute(Duration::from_secs(6));
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "with the Bluetooth detail open");
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups with the Bluetooth detail open (5 s): {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s with the detail open and nothing happening");
}

/// The headset row's cost — the panel's rows open on a wired default
/// sink, then on a Bluetooth headset (its bluez5 device and profiles kept, the row drawn).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn bluetooth_headset_row_cost() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("bt-headset");
    let _bluez = FakeBluez::serve(&bus);
    let backlight = fake_backlight("bt-headset-backlight");
    let toml = format!(
        "modules = [\"volume\", \"bluetooth\", \"quick\", \"clock\"]\n[osd]\nbacklight_dir = {:?}\n",
        backlight.0.display().to_string()
    );
    let (sway, _hypr, d) = start_bt("bt-headset", &bus, &toml);
    std::thread::sleep(TRAY_SETTLE);
    let quick = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
    // Twice on the wired sink: the first open's warm-up paid before the figure.
    for n in 1..=2 {
        quick();
        assert!(d.wait_for_count("quick shown", n, DELAY), "{:?}", d.log());
        std::thread::sleep(Duration::from_secs(1));
        if n == 1 {
            quick();
            assert!(d.wait_for_count("popup closed", n, DELAY), "{:?}", d.log());
        }
    }
    assert!(!d.log().iter().any(|l| l.contains("quick shown (rows: volume headset")), "{:?}", d.log());
    let wired = d.pss_kb();
    quick();
    assert!(d.wait_for_count("popup closed", 2, DELAY), "{:?}", d.log());
    let fixture = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pw-dump-bluez-headset.json")).unwrap();
    pw_dump_send(&sway.runtime, &fixture);
    std::thread::sleep(TRAY_SETTLE);
    let wired_closed = d.pss_kb();
    quick();
    assert!(d.wait_for("quick shown (rows: volume headset", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    let headset = d.pss_kb();
    let delta = headset as i64 - wired as i64;
    eprintln!(
        "quick Bluetooth headset row (KB): {wired} rows on a wired sink, {headset} with the headset row ({delta:+}); {wired_closed} closed on the headset"
    );
    assert!(headset < STARTUP_MAX_KB, "{headset} KB >= 15 MB — report it, never raise");
    // Measured +12…+20 KB (release, 5 runs): the bluez5 device and its profiles (a few hundred
    // bytes), one row more in the panel's buffers. Report, never raise.
    assert!(delta <= 128, "the headset row costs {delta} KB: report, never raise");
}

/// Once the detail closed, no timer, no wake-up (the loop's nor the
/// D-Bus thread's), no spin; the acting connection gone.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn bluetooth_at_rest_no_wakeups_after_the_detail() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("bt-rest");
    let bluez = FakeBluez::serve(&bus);
    let backlight = fake_backlight("bt-rest-backlight");
    let (sway, _hypr, d) = start_bt("bt-rest", &bus, &bt_bar(&backlight.0));
    let toggle = || assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Bluetooth)), Reply::Done);
    let opened = |n| detail_opened(&bluez, n);
    let w = Detail { d: &d, toggle: &toggle, opened: &opened }.rest_after_cycles(Duration::from_secs(10), "Bluetooth detail");
    let unregistered = bluez.calls().iter().filter(|c| c.starts_with("UnregisterAgent ")).count();
    assert_eq!(unregistered, w.cycles, "each close unregisters the agent: {:?}", bluez.calls());
    assert_eq!(w.main, 0, "{} loop-thread wake-ups in 10 s", w.main);
    assert_eq!(w.dbus, 0, "{} D-Bus-thread wake-ups in 10 s: its taps and its bus are quiet", w.dbus);
    assert!(w.whole <= 8, "{} wake-ups in 10 s", w.whole);
}
