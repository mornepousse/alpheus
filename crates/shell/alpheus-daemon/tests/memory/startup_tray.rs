use super::*;

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_open_latency_under_20ms() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("latency");
    let (sway, _hypr, d) = start_launcher_with("latency", &bus, None, &many_apps(), None, true);
    std::thread::sleep(Duration::from_secs(2));
    let mut us = Vec::new();
    for n in 1..=20 {
        cycle(&sway, &d, n);
        us.push(d.last_open_latency_us().expect("the latency is logged"));
    }
    us.sort_unstable();
    let (median, max) = (us[us.len() / 2], us[us.len() - 1]);
    eprintln!("launcher open latency, 20 opens (request accepted → first frame committed): median {median} µs, max {max} µs; {us:?}");
    assert!(median < 20_000, "median {median} µs >= 20 ms: report it with these figures");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_open_close_cycles_no_growth() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cycles");
    let (sway, _hypr, d) = start_launcher_with("cycles", &bus, None, &many_apps(), None, true);
    std::thread::sleep(Duration::from_secs(3)); // startup settled, as in pss_under_budget_and_stable
    let closed = d.pss_kb();
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 1, DELAY), "{:?}", d.log());
    // Typed: the keyboard is bound and its keymap and compose table are
    // compiled — part of what an open launcher costs, measured with it.
    // One continuous wtype invocation, not two: on headless sway
    // (WLR_LIBINPUT_NO_DEVICES=1) the seat's only keyboard capability is
    // wtype's own virtual keyboard, gone the moment its process exits — a
    // second, separate wtype call would find the launcher already closed
    // (the first process exiting looks exactly like the keyboard being
    // unplugged, `new_capability`/`remove_capability` in wayland/input/seat.rs). One
    // process, two `-s` delays, keeps that one virtual keyboard alive from
    // the typing through to the Escape that closes the launcher.
    let typing = wtype_spawn(&sway, &["-s", "300", "synth", "-s", "3000", "-k", "Escape"]);
    std::thread::sleep(Duration::from_millis(1500)); // after "synth" is typed, well before Escape fires
    let open = d.pss_kb();
    // Still well inside the delay before Escape: the launcher must still be
    // open when this PSS was read, or it is not measuring what it claims to.
    assert_eq!(d.count("launcher closed ("), 0, "launcher closed before the 'open' PSS was read: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for_count("launcher closed (escape)", 1, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    // Baseline after one warm-up cycle: the bar's bounded glyph cache now
    // holds the box's glyphs (same convention as pss_under_budget_and_stable).
    let baseline = d.pss_kb();
    // 50 cycles, 17 of them closed by a typed Escape (a keyboard bound and
    // released each time), the others by Mod+Space's toggle.
    for n in 2..=51 {
        if n % 3 == 0 { key_cycle(&sway, &d, n) } else { cycle(&sway, &d, n) }
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.pss_kb();
    eprintln!(
        "launcher PSS: closed {closed} KB, open {open} KB (+{} KB), after one cycle {baseline} KB, after 50 more {end} KB",
        open.saturating_sub(closed)
    );
    assert!(open <= closed + 6 * 1024, "open costs {} KB > 6 MB: report it, never absorb", open - closed);
    assert!(end <= baseline + 1024, "50 open/close cycles grew PSS: {baseline} -> {end} KB");
}

/// 300 fictional source lines in a menu script's shape.
fn source_lines(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("Catégorie {} · Entrée {i}", i / 20)).collect()
}

/// Delivered-source summaries in the log: "launcher sources: <n> entries, <ms> ms after the request"
/// (not the "previous open's are still being read" notice).
fn source_summaries(d: &Daemon) -> Vec<String> {
    d.log()
        .into_iter()
        .filter(|l| l.split_once("launcher sources: ").is_some_and(|(_, r)| r.starts_with(|c: char| c.is_ascii_digit())))
        .collect()
}

/// ms from a summary line.
fn entries_ms(line: &str) -> Option<u64> {
    line.rsplit_once(", ")?.1.strip_suffix(" ms after the request")?.trim().parse().ok()
}

/// PSS with no source and with a 300-line source, open latency with it (the box
/// shows at once, the entries follow), and 0 wake-ups at rest after. Printed for docs/measurements.md; the
/// latency keeps the launcher's 20 ms budget, the rest its <= 4 wake-ups.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_sources_pss_latency_and_rest() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("sources");
    for lines in [0, 300] {
        let build = move |runtime: &Path| fake_source(runtime, "Outils", &source_lines(lines));
        let toml: Option<&dyn Fn(&Path) -> String> = if lines > 0 { Some(&build) } else { None };
        let (sway, _hypr, d) = start_launcher(&format!("sources-{lines}"), &bus, Some(AT_REST), &many_apps(), toml);
        std::thread::sleep(Duration::from_secs(3));
        let closed = d.pss_kb();
        let (mut us, mut open) = (Vec::new(), 0);
        for n in 1..=21 {
            assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
            assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
            if lines > 0 {
                let t = Instant::now();
                while source_summaries(&d).len() < n && t.elapsed() < DELAY {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(source_summaries(&d).len() >= n, "{:?}", d.log());
            }
            us.push(d.last_open_latency_us().expect("the latency is logged"));
            std::thread::sleep(Duration::from_millis(300)); // past the toggle debounce
            if n == 1 {
                open = d.pss_kb();
            }
            assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
            assert!(d.wait_for_count("launcher closed (", n, DELAY), "{:?}", d.log());
        }
        let mut ms: Vec<u64> = source_summaries(&d).iter().filter_map(|l| entries_ms(l)).collect();
        us.sort_unstable();
        ms.sort_unstable();
        std::thread::sleep(Duration::from_secs(3));
        let (before, ticks) = (d.wakeups(), d.cpu_ticks());
        std::thread::sleep(Duration::from_secs(5));
        let wakeups = d.wakeups().saturating_sub(before);
        assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon after source runs");
        let after = d.pss_kb();
        eprintln!(
            "launcher sources, {lines}-line source: PSS closed {closed} KB, open {open} KB (+{} KB), after 21 opens {after} KB; \
             open latency median {} us (max {}); entries median {:?} ms (max {:?}); wake-ups at rest (5 s): {wakeups}",
            open.saturating_sub(closed),
            us[us.len() / 2],
            us[us.len() - 1],
            ms.get(ms.len() / 2),
            ms.last()
        );
        assert!(us[us.len() / 2] < 20_000, "median open latency {} us >= 20 ms: report it", us[us.len() / 2]);
        assert!(wakeups <= 4, "{wakeups} wake-ups in 5 s at rest after source runs");
    }
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_launcher_cycle() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("launcher-rest");
    let (sway, _hypr, d) = start_launcher("launcher-rest", &bus, Some(AT_REST), &[], None);
    std::thread::sleep(Duration::from_secs(2));
    let threads = d.threads();
    // Closed by a typed Escape: a key that closes arms sctk's repeat timer
    // after the keyboard is released; it must fire once
    // and go, never keep re-arming.
    key_cycle(&sway, &d, 1);
    // A script menu whose client goes away: its watch must go with it.
    let mut client = UnixStream::connect(socket_path(&sway.runtime)).unwrap();
    client.write_all(&encode_request(&Request::Dmenu { prompt: None, lines: vec!["a".into()], flags: DmenuFlags::default() })).unwrap();
    assert!(d.wait_for_count("launcher shown on", 2, DELAY), "{:?}", d.log());
    drop(client);
    assert!(d.wait_for("launcher closed (close)", DELAY), "{:?}", d.log());
    // Past REQUEST_DEADLINE: a timer that keeps re-arming, a keyboard repeat
    // or a watch left behind shows up below as wake-ups.
    std::thread::sleep(Duration::from_secs(3));
    let (before, ticks) = (d.wakeups(), d.cpu_ticks());
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.wakeups().saturating_sub(before);
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon after a launcher cycle");
    eprintln!("wake-ups at rest after a launcher cycle (5 s): {delta}; threads {} (before the cycle: {threads})", d.threads());
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after the launcher was used");
    assert_eq!(d.threads(), threads, "no thread left by the launcher");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_threads_back_to_baseline() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("launcher-threads");
    let (sway, _hypr, d) = start_launcher("launcher-threads", &bus, Some(AT_REST), &many_apps(), None);
    std::thread::sleep(Duration::from_secs(2));
    let before = d.threads();
    cycle(&sway, &d, 1);
    let t = Instant::now();
    while d.threads() != before {
        assert!(t.elapsed() < Duration::from_secs(1), "{} threads 1 s after close, {before} before open", d.threads());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A dmenu of 100,000 short lines, open
/// PSS and its value 1 s after cancel — printed, no assertion (the budgets
/// above already cover growth and the 6 MB open margin on a realistic
/// catalog; this is the worst-case dmenu size, reported for docs/measurements.md).
/// The request itself goes through `alpheus_launch::client::client_error::exchange` on its own
/// thread, exactly as the shipped client would send it; a typed Escape
/// cancels it, as a person would.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn large_dmenu_pss_is_reported() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("large-dmenu");
    let (sway, _hypr, d) = start_launcher("large-dmenu", &bus, None, &[], None);
    std::thread::sleep(Duration::from_secs(2));
    let closed = d.pss_kb();
    let socket = socket_path(&sway.runtime);
    let lines: Vec<String> = (0..100_000).map(|i| format!("entry-{i}")).collect();
    let menu = std::thread::spawn(move || {
        alpheus_launch::client::client_error::exchange(&socket, &Request::Dmenu { prompt: None, lines, flags: DmenuFlags::default() })
    });
    assert!(d.wait_for("launcher shown on", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // ranked and drawn
    let open = d.pss_kb();
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert_eq!(menu.join().unwrap(), Ok(Reply::Cancelled));
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    let after = d.pss_kb();
    eprintln!(
        "large dmenu (100,000 lines) PSS: {closed} KB closed, {open} KB open (+{} KB), {after} KB 1 s after cancel (+{} KB vs closed)",
        open.saturating_sub(closed),
        after.saturating_sub(closed)
    );
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn pss_under_budget_and_stable() {
    const RETURN_MARGIN_KB: u64 = 2 * 1024;
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("memory");
    let _workstation = Workstation::serve(&bus);
    let (sway, hypr, d) = start("memory", 3, &bus, None, Some("[resources]\ninterval = 1\n"), PwDump::Busy);
    // 3 s: startup is over (fonts, pw-dump's first array, the D-Bus initial
    // state, their release_memory): `initial` is a settled figure, which the
    // return-margin check below needs.
    std::thread::sleep(Duration::from_secs(3));
    let initial = d.pss_kb();
    // Fonts: regular + bold ≈ 2 MB (the whole font database: ≈ 47 MB);
    // the first three modules measured ≈ 12 MB here; the D-Bus source and the sound source
    // must fit in what is left.
    assert!(initial < STARTUP_MAX_KB, "startup: PSS {initial} KB >= 15 MB: run startup_pss_per_source and report it, never raise");
    let mut n = 0;
    pump(&hypr, Duration::from_secs(10), &mut n); // warm-up
    // A first unplug/replug cycle before `baseline` (the first three modules):
    // `baseline` and `end` are read in comparable states.
    sway.command("output HEADLESS-2 disable");
    std::thread::sleep(Duration::from_secs(1));
    sway.command("output HEADLESS-2 enable");
    std::thread::sleep(Duration::from_secs(1));
    let baseline = d.pss_kb();
    for _ in 0..4 {
        pump(&hypr, Duration::from_secs(8), &mut n);
        sway.command("output HEADLESS-2 disable");
        std::thread::sleep(Duration::from_secs(1));
        sway.command("output HEADLESS-2 enable");
        std::thread::sleep(Duration::from_secs(1));
    }
    let end = d.pss_kb();
    eprintln!(
        "PSS: {initial} KB at startup, {baseline} KB after warm-up, {end} KB after {n} events, 5 plug cycles, pw-dump deltas every 10 ms"
    );
    // The resident budget of docs/decisions.md ("Everything alpheus keeps resident fits in
    // 15 MB at rest"); measured 11.3 to 11.9 MB, never raise.
    assert!(end < 15 * 1024, "PSS {end} KB >= 15 MB");
    assert!(end <= baseline + 1024, "growth: {baseline} -> {end} KB");
    assert!(end.abs_diff(initial) <= RETURN_MARGIN_KB, "PSS does not come back close to the start: {initial} KB -> {end} KB");
    assert!(d.log().iter().all(|l| !l.contains("sound source down")), "pw-dump kept up: {:?}", d.log());
}

/// Startup PSS per source, against the firm 15 MB budget: the first three modules
/// (workspaces, window, clock) alone, then each new source on its own, then everything. Printed:
/// which source costs what.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn startup_pss_per_source() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("per-source");
    let _workstation = Workstation::serve(&bus);
    // The system manager at count 0: only the `+ failed` case reads it.
    let _systemd = FakeSystemd::serve(&bus, 0);
    let mut cases = vec![
        // The case names are what docs/measurements.md cites next to its figures: keep them.
        ("bar only", "\"workspaces\", \"window\", \"clock\"", ""),
        ("+ sound", "\"workspaces\", \"window\", \"volume\", \"clock\"", ""),
        ("+ D-Bus", "\"workspaces\", \"window\", \"network\", \"bluetooth\", \"battery\", \"clock\"", ""),
        ("+ resources", "\"workspaces\", \"window\", \"resources\", \"clock\"", ""),
        ("+ launcher", "\"launcher\", \"workspaces\", \"window\", \"clock\"", ""),
        ("everything", every_module!(), ""),
        ("+ privacy", concat!(every_module!(), ", \"privacy\""), ""),
        ("+ clipboard", every_module!(), "[clipboard]\nenabled = true\n"),
    ];
    // Another build under test (`ALPHEUS_DEMON_UNDER_TEST`, a base from before the module) does
    // not know its name.
    if std::env::var_os("ALPHEUS_DEMON_UNDER_TEST").is_none() {
        // `[failed]` at its defaults: `subscribe = true`.
        cases.push(("+ failed", concat!(every_module!(), ", \"failed\""), ""));
        // A Bluetooth pill alone: the BlueZ domain without its module, and no pw-dump.
        cases.push(("+ osd kinds", "\"workspaces\", \"window\", \"osd\", \"clock\"", "[osd]\nkinds = [\"bluetooth\"]\n"));
        // The keyboard module on the isolated Sway: one GET_INPUTS and two more events.
        cases.push(("+ keyboard", concat!(every_module!(), ", \"keyboard\""), ""));
    }
    let mut report = Vec::new();
    let mut anonymous = Vec::new();
    for (i, (what, modules, extra)) in cases.iter().enumerate() {
        let toml = format!("modules = [{modules}]\n{extra}");
        let (_sway, _hypr, d) = start(&format!("per-source-{i}"), 3, &bus, None, Some(&toml), PwDump::Silent);
        std::thread::sleep(Duration::from_secs(3)); // as in pss_under_budget_and_stable
        report.push((*what, d.pss_kb()));
        anonymous.push((*what, d.anon_kb()));
    }
    // `[wallpaper]` on with an image remembered: decoded and drawn at start, the frame freed after
    // its commit. Only for a build that knows the table.
    if binary_knows(&daemon_binary(), "wallpaper.dir must be") {
        let (pss, anon) = startup_with_a_remembered_wallpaper(&bus);
        report.push(("+ wallpaper", pss));
        anonymous.push(("+ wallpaper", anon));
    }
    eprintln!("startup PSS per source (KB): {report:?}");
    eprintln!("startup anonymous per source (KB): {anonymous:?}");
    for (what, kb) in &report {
        assert!(*kb < STARTUP_MAX_KB, "{what}: {kb} KB >= 15 MB — report it with these figures, never raise: {report:?}");
    }
    // With nothing captured, the module keeps a small graph and draws nothing.
    let kb = |w: &str| report.iter().find(|(what, _)| *what == w).map(|(_, kb)| *kb).unwrap();
    let (everything, privacy) = (kb("everything"), kb("+ privacy"));
    assert!(privacy <= everything + 256, "+ privacy {privacy} KB vs everything {everything} KB: more than 256 KB at rest");
    // The failed count is a number per manager and a listener, nothing kept.
    if let Some((_, failed)) = report.iter().find(|(what, _)| *what == "+ failed") {
        assert!(*failed <= everything + 256, "+ failed {failed} KB vs everything {everything} KB: more than 256 KB at rest");
    }
    // The layout and the mode are two short strings: no source of their own.
    if let Some((_, keyboard)) = report.iter().find(|(what, _)| *what == "+ keyboard") {
        assert!(*keyboard <= everything + 256, "+ keyboard {keyboard} KB vs everything {everything} KB: more than 256 KB at rest");
    }
    // A kind brings its source and nothing else: at most the D-Bus case's cost over the bar alone.
    if let Some((_, kinds)) = report.iter().find(|(what, _)| *what == "+ osd kinds") {
        let (bar, dbus) = (kb("bar only"), kb("+ D-Bus"));
        assert!(*kinds <= dbus.max(bar) + 256, "+ osd kinds {kinds} KB vs + D-Bus {dbus} KB: more than one domain's cost");
    }
    // The history on, nothing copied yet, reports a small step (report, never raise).
    let clipboard = kb("+ clipboard");
    assert!(clipboard <= everything + 256, "+ clipboard {clipboard} KB vs everything {everything} KB: more than 256 KB at rest");
    // The remembered wallpaper drawn is one surface per output and its shm buffer (report, never raise).
    if let Some((_, wallpaper)) = report.iter().find(|(what, _)| *what == "+ wallpaper") {
        assert!(*wallpaper <= everything + 256, "+ wallpaper {wallpaper} KB vs everything {everything} KB: more than 256 KB at rest");
    }
}

/// Every module, and launcher.toml's `[wallpaper]` with `b.png` remembered: the daemon's PSS and
/// anonymous KB 3 s after the remembered `b.png` (a real image) was drawn at start.
fn startup_with_a_remembered_wallpaper(bus: &PrivateBus) -> (u64, u64) {
    let sway = Sway::start("per-source-wallpaper", 3);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    for f in ["a.png", "b.png"] {
        std::fs::write(walls.join(f), common::images::small_png()).unwrap();
    }
    alpheus_base::files::state_file::save_wallpaper(&sway.runtime.join("state/alpheus"), "b.png").unwrap();
    let launcher_toml = format!("[wallpaper]\ndir = {:?}\n", walls.display().to_string());
    let bar_toml = format!("modules = [{}]\n", every_module!());
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(&bar_toml),
            launcher_toml: Some(&launcher_toml),
            system_bus: Some(&bus.address),
            pw_dump: PwDump::Silent,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-3", DELAY), "{:?}", d.log());
    assert!(d.wait_for("wallpaper: applied", DELAY), "the remembered wallpaper was not applied: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(3)); // as the other cases
    (d.pss_kb(), d.anon_kb())
}

/// DejaVu Sans Mono (the default `[font] fallback`): printed for the task
/// report — what loading it costs at startup while unused, and what
/// actually drawing from it costs once a title needs it (✳◐◑◒, the glyphs
/// `fallback_font_draws_a_symbol_the_main_family_lacks` and
/// `uncovered_character_is_masked_with_a_consistent_width`, in
/// `painter/mod.rs`, cover unit-wise).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn fallback_font_pss_cost() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("fallback-pss");
    let (_sway, hypr, d) = start("fallback-pss", 1, &bus, None, Some("modules = [\"window\", \"clock\"]\n"), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(3)); // startup settled: fonts loaded, DejaVu Sans Mono unused so far
    let startup = d.pss_kb();
    // A title with the bug's own symbols, covered only by the fallback.
    hypr.write("activewindow>>app,\u{2733} build \u{25D0}\u{25D1}\u{25D2}\u{25D3}\n");
    std::thread::sleep(Duration::from_millis(500));
    let rendered = d.pss_kb();
    eprintln!("PSS: {startup} KB at startup (DejaVu Sans Mono loaded, unused), {rendered} KB after rendering a title with ✳◐◑◒ from it");
    assert!(startup < STARTUP_MAX_KB, "startup: {startup} KB >= 15 MB");
    assert!(rendered < STARTUP_MAX_KB, "after rendering the fallback glyphs: {rendered} KB >= 15 MB");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("rest");
    let _workstation = Workstation::serve(&bus);
    let (_sway, _hypr, d) = start("rest", 3, &bus, None, Some(AT_REST), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(2)); // end of startup
    let before = d.wakeups();
    let sound_before = d.thread_wakeups("sound").expect("the sound thread runs");
    let dbus_before = d.thread_wakeups("D-Bus").expect("the D-Bus thread runs");
    let threads = d.threads();
    let ticks = d.cpu_ticks();
    std::thread::sleep(Duration::from_secs(5));
    assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "the daemon at rest");
    let delta = d.wakeups().saturating_sub(before);
    let sound = d.thread_wakeups("sound").unwrap().saturating_sub(sound_before);
    let dbus = d.thread_wakeups("D-Bus").unwrap().saturating_sub(dbus_before);
    eprintln!("wake-ups at rest (5 s): {delta} in all, sound thread {sound}, D-Bus thread {dbus}; {threads} threads");
    // The sound and D-Bus sources are up and block without a timeout: a
    // source down would retry (1 s, 2 s…) and wake the daemon.
    assert!(d.log().iter().all(|l| !l.contains("source down")), "every source up: {:?}", d.log());
    // Nothing changes on the bus nor in PipeWire: a single wake-up of one of
    // these threads is a poll (a loop with a timeout somewhere).
    assert_eq!((sound, dbus), (0, 0), "a source thread wakes at rest");
    // The first three modules observed 0 to 2; a 1 Hz tick would add ≈ 5.
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest");
    // Loop, guard, compositor, one rayon, sound, D-Bus (libdbus has no
    // thread of its own), plus transient command reapers.
    assert!(threads <= 12, "{threads} threads");
}

/// The local time of day `minutes` from now, as `HH:MM`.
fn hhmm_from_now(minutes: i64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    let t = alpheus_base::sys::clock::LocalTime::from_epoch(now + minutes * 60);
    format!("{:02}:{:02}", t.hour, t.minute)
}

/// What a bar costs at rest: its threads once stable, and the loop thread's and the whole daemon's
/// wake-ups over 5 s away from the minute's turn (the clock is the only timer then).
fn rest_cost(name: &str, toml: &str) -> (usize, u64, u64) {
    let bus = PrivateBus::start(name);
    let _workstation = Workstation::serve(&bus);
    let (_sway, _hypr, d) = start(name, 3, &bus, None, Some(toml), PwDump::Silent);
    let threads = wait_for_stable_threads(&d, Duration::from_secs(5));
    let rest = Duration::from_secs(5);
    away_from_the_minute(rest);
    let (all, main) = (d.wakeups(), d.main_thread_wakeups());
    std::thread::sleep(rest);
    let (all, main) = (d.wakeups().saturating_sub(all), d.main_thread_wakeups().saturating_sub(main));
    assert_eq!(d.threads(), threads, "a thread appeared at rest ({name})");
    eprintln!("{name}: {threads} threads, {main} loop wake-ups, {all} in all (5 s)");
    (threads, main, all)
}

/// A bar with an `[auto]` table (a night light whose window covers now, the headset pause) costs the
/// same threads and wakes the loop no more than the same bar without it: the comparison is against
/// the bar of this very run, so a thread added anywhere else never blames `[auto]`.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn auto_costs_no_thread_and_no_wakeup() {
    require_release(cfg!(debug_assertions));
    let table =
        format!("[auto]\nnight_light = {{ from = \"{}\", to = \"{}\" }}\nheadset_pause = true\n", hhmm_from_now(-120), hhmm_from_now(120));
    let (base, off_main, off_all) = rest_cost("auto-base", AT_REST);
    let (with, on_main, on_all) = rest_cost("auto-on", &format!("{AT_REST}{table}"));
    assert_eq!(with, base, "a thread the [auto] feature started");
    assert!(on_main <= off_main, "[auto] woke the loop: {on_main} against {off_main} loop wake-ups in 5 s");
    assert!(on_all <= off_all + 1, "[auto] woke the daemon: {on_all} against {off_all} wake-ups in 5 s");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_tick_at_the_configured_interval() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cadence");
    let toml = "modules = [\"workspaces\", \"resources\", \"clock\"]\n[resources]\ninterval = 1\n";
    // One output: one redraw round trip per tick, not three.
    let (_sway, _hypr, d) = start("cadence", 1, &bus, None, Some(toml), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(2));
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop wake-ups in 5 s at interval = 1: {delta}");
    // 5 ticks: each wakes the loop once for its timer, and a reading that
    // changes the bar adds further round trips (redraw commit, buffer
    // release, frame callback) — measured steadily at ~3 context switches
    // per tick with 1 output (2026-10-05, release, one machine: 15, 15,
    // 17, 15 over 4 runs). ≥ 4: it really ticks every second; ≤ 20: never
    // faster — halving the period (the `ToDuration(period / 2)` mutation)
    // measured 27, comfortably outside this range. A range of 4..=12
    // cannot hold the steady ~15-17: the bounds come from measurements,
    // not from loosening to paper over a bug.
    assert!((4..=20).contains(&delta), "{delta} loop wake-ups in 5 s at interval = 1");
}

const EVERY_ITEM: &str = "show = [\"cpu\", \"memory\", \"temperature\", \"net\", \"disk\", \"gpu\"]\n";

/// The resources items `net`, `disk`, `gpu` and the do-not-disturb duration: the one-time cost of all six items over the default three (two fresh
/// daemons, same tick rate), then, in the six-item daemon, what ~60 more passes keep. PSS
/// without the shm pools: the compositor maps those too, so they move on their own.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_pss_default_and_every_item() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("res-items");
    let bar = |extra: &str| format!("modules = [\"workspaces\", \"resources\", \"clock\"]\n[resources]\ninterval = 1\n{extra}");
    let default = {
        let (_sway, _hypr, d) = start("res-items-a", 1, &bus, None, Some(&bar("")), PwDump::Silent);
        std::thread::sleep(Duration::from_secs(3));
        d.pss_kb()
    };
    let (_sway, _hypr, d) = start("res-items-b", 1, &bus, None, Some(&bar(EVERY_ITEM)), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(3));
    let (settled, settled_shm) = d.pss_and_shm_kb();
    std::thread::sleep(Duration::from_secs(60));
    let (later, later_shm) = d.pss_and_shm_kb();
    let (own_settled, own_later) = (settled - settled_shm, later - later_shm);
    eprintln!(
        "resources PSS (KB): {default} with the default items, {settled} with all six; own memory {own_settled} settled, {own_later} after ~60 more passes"
    );
    assert!(settled <= default + 384, "every item costs {} KB over the default", settled.saturating_sub(default));
    assert!(
        own_later <= own_settled + 64,
        "~60 passes with all six items grew the daemon's own memory by {} KB",
        own_later.saturating_sub(own_settled)
    );
}

/// Every `[resources]` key that changes what a pass reads, on top of `EVERY_ITEM`.
const EVERY_KEY: &str = "net_interface = \"lo\"\ndisk_mounts = [\"/\", \"/tmp\"]\ngpu_metric = \"both\"\n";

/// The keys of `EVERY_KEY`: their one-time cost over `EVERY_ITEM` alone (two fresh daemons, same
/// tick rate), then, in the daemon with every key, what ~60 more passes keep. Both bounds read
/// `Pss_Anon` (smaps_rollup: heap, stacks, caches; no file pages, no shm pools): the file pages'
/// PSS moved by ±250 KB between runs with other daemons up on the machine, in both directions,
/// and a leak is anonymous memory. PSS is printed alongside.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_pss_every_key() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("res-keys");
    let bar = |extra: &str| format!("modules = [\"workspaces\", \"resources\", \"clock\"]\n[resources]\ninterval = 1\n{EVERY_ITEM}{extra}");
    let (item_pss, item_anon) = {
        let (_sway, _hypr, d) = start("res-keys-a", 1, &bus, None, Some(&bar("")), PwDump::Silent);
        std::thread::sleep(Duration::from_secs(3));
        (d.pss_kb(), d.pss_anon_kb())
    };
    let (_sway, _hypr, d) = start("res-keys-b", 1, &bus, None, Some(&bar(EVERY_KEY)), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(3));
    let (key_pss, key_anon) = (d.pss_kb(), d.pss_anon_kb());
    std::thread::sleep(Duration::from_secs(60));
    let later_anon = d.pss_anon_kb();
    eprintln!(
        "resources PSS (KB): {item_pss} with every item, {key_pss} with every key too; Pss_Anon {item_anon} with every item, {key_anon} with every key, {later_anon} after ~60 more passes"
    );
    assert!(key_anon <= item_anon + 128, "every key costs {} KB over every item (Pss_Anon)", key_anon.saturating_sub(item_anon));
    assert!(
        later_anon <= key_anon + 64,
        "~60 passes with every key grew the daemon's anonymous memory by {} KB",
        later_anon.saturating_sub(key_anon)
    );
}

/// All six items tick at the configured rate: none adds a timer of its own.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_every_item_ticks_at_the_same_rate() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cadence-all");
    let toml = format!("modules = [\"workspaces\", \"resources\", \"clock\"]\n[resources]\ninterval = 1\n{EVERY_ITEM}");
    let (_sway, _hypr, d) = start("cadence-all", 1, &bus, None, Some(&toml), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(2));
    let before = d.main_thread_wakeups();
    std::thread::sleep(Duration::from_secs(5));
    let delta = d.main_thread_wakeups().saturating_sub(before);
    eprintln!("loop wake-ups in 5 s at interval = 1, six items: {delta}");
    assert!((4..=20).contains(&delta), "{delta} loop wake-ups in 5 s at interval = 1, six items");
}

/// The D-Bus source reconnects after the system bus restarts (dbus.service
/// restarted, a crash): each reconnection must leave no thread behind.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn no_thread_leak_across_system_bus_restarts() {
    require_release(cfg!(debug_assertions));
    let mut bus = PrivateBus::start("restarts");
    let (_sway, _hypr, d) = start("restarts", 1, &bus, None, Some(AT_REST), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(2));
    let before = d.threads();
    for round in 1..=2 {
        bus.restart();
        // Down, then reconnected at the first retry (1 s, then 2 s). The
        // "down" log line itself is rate-limited:
        // only the first outage ever, or one after a SUCCEEDED session,
        // is logged (`first || succeeded` in `run_supervised`); a session
        // counts as succeeded only once it has run for `STABLE_DURATION`
        // (10 s) — this private bus has no NetworkManager/UPower/BlueZ to
        // generate a second publication, so the reconnected session must
        // simply stay up that long before the next restart, or its outage
        // would be silently folded into the previous "down" count instead
        // of logging a fresh line (a wait of 5 s undershoots
        // STABLE_DURATION: the real rate-limiting rule applies).
        std::thread::sleep(Duration::from_secs(11));
        let downs = d.log().iter().filter(|l| l.contains("D-Bus source down")).count();
        assert_eq!(downs, round, "one outage per restart, then reconnected: {:?}", d.log());
    }
    let after = d.threads();
    eprintln!("threads: {before} before, {after} after two system bus restarts");
    assert_eq!(after, before, "a reconnection leaves no thread behind");
    assert!(after <= 12, "{after} threads");
}

/// The D-Bus source costs exactly one thread, its own (`D-Bus`): no
/// executor, reactor or pool thread behind it (zbus had two, plus
/// `blocking`'s). Same bar but for the three D-Bus modules, on the same
/// recorded workstation.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_d_bus_source_costs_one_thread() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("one-thread");
    let _workstation = Workstation::serve(&bus);
    let without = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let with = "modules = [\"workspaces\", \"window\", \"network\", \"bluetooth\", \"battery\", \"clock\"]\n";
    let (_s1, _h1, a) = start("one-thread-a", 1, &bus, None, Some(without), PwDump::Silent);
    let (_s2, _h2, b) = start("one-thread-b", 1, &bus, None, Some(with), PwDump::Silent);
    // Bounded poll instead of a fixed sleep: both settled once their thread
    // count stops changing (the D-Bus initial state read adds nothing further).
    let ta = wait_for_stable_threads(&a, Duration::from_secs(5));
    let tb = wait_for_stable_threads(&b, Duration::from_secs(5));
    assert!(b.log().iter().all(|l| !l.contains("source down")), "the D-Bus source up: {:?}", b.log());
    eprintln!("threads: {ta} without the D-Bus modules, {tb} with them");
    assert_eq!(tb, ta + 1, "the D-Bus source must cost its own thread and nothing else");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn ten_fake_items_cost_at_most_2_mb() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("tray-cost");
    let without = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let with = "modules = [\"workspaces\", \"window\", \"tray\", \"clock\"]\n";
    // Each configuration alone, its daemon gone before the next starts: two
    // daemons of the same binary would split their shared pages (PSS).
    let base = {
        let (_sway, _hypr, d) = start("tray-cost-a", 1, &bus, None, Some(without), PwDump::Silent);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let empty = {
        let session = PrivateBus::start("tray-cost-empty");
        let (_sway, _hypr, d) = start("tray-cost-b", 1, &bus, Some(&session), Some(with), PwDump::Silent);
        tray_up(&d, &session);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let full = {
        let session = PrivateBus::start("tray-cost-full");
        let (_sway, _hypr, d) = start("tray-cost-c", 1, &bus, Some(&session), Some(with), PwDump::Silent);
        let _items = populate(&d, &session);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let module_cost = empty.saturating_sub(base);
    let items_cost = full.saturating_sub(empty);
    eprintln!(
        "tray PSS (KB): {base} without the module, {empty} with an empty tray (module cost {module_cost}), \
         {full} with 10 fake items (items cost {items_cost})"
    );
    assert!(items_cost <= 2048, "10 fake items cost {items_cost} KB, budget 2,048 KB (module alone: {module_cost} KB)");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_a_populated_tray() {
    const REST: Duration = Duration::from_secs(10);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("tray-rest");
    let session = PrivateBus::start("tray-rest-session");
    let toml = "modules = [\"workspaces\", \"window\", \"tray\", \"clock\"]\n";
    let (_sway, _hypr, d) = start("tray-rest", 1, &bus, Some(&session), Some(toml), PwDump::Silent);
    let _items = populate(&d, &session);
    std::thread::sleep(TRAY_SETTLE);
    away_from_the_minute(REST);
    let before = d.wakeups();
    let main_before = d.main_thread_wakeups();
    let ticks = d.cpu_ticks();
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "the daemon with a populated tray");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest with a populated tray (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert!(
        d.log().iter().all(|l| !l.contains("source down") && !l.contains("tray: no session bus")),
        "every source up, a session bus found: {:?}",
        d.log()
    );
    // The budget, ≤ 4 in 5 s for the whole daemon, over 10 s.
    assert!(delta <= 8, "{delta} wake-ups in 10 s at rest with the tray populated");
    // No minute boundary inside the window: the loop thread has nothing to
    // do. A call still pending would fire its 2 s deadline here, a timer of
    // any period up to 10 s would show at least once.
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s at rest (no clock tick in the window)");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_tray_adds_no_thread() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("tray-threads");
    let without = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let with = "modules = [\"workspaces\", \"window\", \"tray\", \"clock\"]\n";
    let (_sway_a, _hypr_a, d_without) = start("tray-threads-a", 1, &bus, None, Some(without), PwDump::Silent);
    let session = PrivateBus::start("tray-threads-session");
    let (_sway_b, _hypr_b, d_with) = start("tray-threads-b", 1, &bus, Some(&session), Some(with), PwDump::Silent);
    let _items = populate(&d_with, &session);
    let ta = wait_for_stable_threads(&d_without, Duration::from_secs(5));
    let tb = wait_for_stable_threads(&d_with, Duration::from_secs(5));
    eprintln!("threads: {ta} without the tray, {tb} with it and 10 fake items");
    assert_eq!(tb, ta, "the tray's fd is a calloop source on the loop thread: it must cost no extra thread");
}

/// The tray alone then the clock: the first icon is
/// cell 1, x = 12 inside it at any monospace advance of the test machine.
const ICON: (u32, u32) = (12, 10);
/// Headless sway's output is 1280 px wide and, with no window module, the
/// clock sits at the right end of the bar (measured by a click scan:
/// x = 1170..1260 hit it): x = 1240 is inside its text.
const CLOCK: (u32, u32) = (1280 - 40, 10);

#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn popups_free_everything_on_close() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("tray-popups");
    let session = PrivateBus::start("tray-popups-session");
    // Tooltips off: the pointer rests on the icon after each right click, and
    // a tooltip would add its own "popup closed" lines to the count.
    let toml = "modules = [\"tray\", \"clock\"]\ntooltips = false\n[clock]\ncalendar = true\n";
    let (sway, _hypr, d) = start("tray-popups", 1, &bus, Some(&session), Some(toml), PwDump::Silent);
    tray_up(&d, &session);
    let _item = FakeItem::start(&session, Spec::kde(1));
    assert!(d.wait_for("tray: icons shown: 1", DELAY), "{:?}", d.log());
    // Cycle n: the menu (right click, Escape), then the calendar (a click on
    // the clock opens it, a second one closes it) — exactly two
    // "popup closed" lines per cycle.
    let cycle = |n: usize| {
        sway.click(ICON.0, ICON.1, "button3");
        assert!(d.wait_for_count("menu shown", n, DELAY), "cycle {n}: {:?}", d.log());
        assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success(), "wtype");
        assert!(d.wait_for_count("popup closed", 2 * n - 1, DELAY), "cycle {n}: {:?}", d.log());
        sway.click(CLOCK.0, CLOCK.1, "button1");
        assert!(d.wait_for_count("calendar shown", n, DELAY), "cycle {n}: {:?}", d.log());
        sway.click(CLOCK.0, CLOCK.1, "button1");
        assert!(d.wait_for_count("popup closed", 2 * n, DELAY), "cycle {n}: {:?}", d.log());
    };
    // Warm-up: what the first open builds once and keeps by design (the
    // glyphs of the menu and calendar in the shared glyph cache, wtype's
    // virtual keyboard keymap) is in the baseline, not in the difference.
    cycle(1);
    std::thread::sleep(Duration::from_millis(500));
    let baseline = d.pss_kb();
    for n in 2..=21 {
        cycle(n);
    }
    std::thread::sleep(Duration::from_millis(500));
    let end = d.pss_kb();
    eprintln!("PSS: {baseline} KB baseline (after one warm-up cycle), {end} KB after 20 menu/calendar open-close cycles");
    assert!(end.abs_diff(baseline) <= 512, "popups leak: {baseline} KB -> {end} KB");
}

/// A bar with only the clock: its text starts at cell 1, so x = 40 is inside it (as in the
/// headless suite's `clock_bar`).
const CLOCK_ONLY: (u32, u32) = (40, 10);

/// One module tooltip cycle on the clock: the pointer arrives, the tooltip shows after ½ s, the
/// pointer leaves the bar and it closes; `n` is the cycle's number from 1.
fn clock_tooltip_cycle(sway: &Sway, d: &Daemon, n: usize) {
    sway.hover(640, 400);
    sway.hover(CLOCK_ONLY.0, CLOCK_ONLY.1);
    assert!(d.wait_for_count("tooltip shown", n, DELAY), "cycle {n}: {:?}", d.log());
    sway.hover(640, 400);
    assert!(d.wait_for_count("popup closed (hover ended)", n, DELAY), "cycle {n}: {:?}", d.log());
}

/// The clock's tooltip, shown and closed 20 times after one warm-up, keeps nothing: its text, its
/// row and its popup surface go with it. The bound is on anonymous memory (the pools and the file
/// pages move with the machine); PSS printed for docs/measurements.md.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn module_tooltips_free_everything_on_close() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("module-tooltips");
    let (sway, _hypr, d) = start("module-tooltips", 1, &bus, None, Some("modules = [\"clock\"]\n"), PwDump::Silent);
    std::thread::sleep(Duration::from_millis(500)); // configured and drawn
    let at_rest = d.pss_kb();
    // Warm-up: the tooltip's glyphs in the shared cache and its first pool are in the baseline.
    clock_tooltip_cycle(&sway, &d, 1);
    std::thread::sleep(Duration::from_millis(500));
    let (warm_pss, warm_anon) = (d.pss_kb(), d.anonymous_kb());
    sway.hover(CLOCK_ONLY.0, CLOCK_ONLY.1);
    assert!(d.wait_for_count("tooltip shown", 2, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(300));
    let shown = d.pss_kb();
    sway.hover(640, 400);
    assert!(d.wait_for_count("popup closed (hover ended)", 2, DELAY), "{:?}", d.log());
    for n in 3..=22 {
        clock_tooltip_cycle(&sway, &d, n);
    }
    std::thread::sleep(Duration::from_millis(500));
    let (end_pss, end_anon) = (d.pss_kb(), d.anonymous_kb());
    eprintln!(
        "module tooltip PSS: {at_rest} KB at rest, {warm_pss} KB after the warm-up, {shown} KB shown, {end_pss} KB after 20 more \
         cycles; anonymous {warm_anon} -> {end_anon} KB"
    );
    assert!(end_anon <= warm_anon + 128, "module tooltips leak: anonymous {warm_anon} KB -> {end_anon} KB after 20 cycles");
}

/// After a module tooltip was shown and closed, the loop sleeps: no hover timer is left behind.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_module_tooltip() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("module-tooltip-rest");
    let (sway, _hypr, d) = start("module-tooltip-rest", 1, &bus, None, Some("modules = [\"clock\"]\n"), PwDump::Silent);
    std::thread::sleep(Duration::from_millis(500));
    clock_tooltip_cycle(&sway, &d, 1);
    std::thread::sleep(Duration::from_secs(1));
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "the daemon after a module tooltip");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after a module tooltip (5 s): {delta} whole daemon, {main_delta} loop thread; {} threads", d.threads());
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s at rest after a module tooltip");
    assert!(delta <= 4, "{delta} wake-ups in 5 s at rest after a module tooltip");
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn startup_pss_with_the_tray_under_15_mb() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("tray-startup");
    let _workstation = Workstation::serve(&bus);
    let session = PrivateBus::start("tray-startup-session");
    let toml = "modules = [\"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", \
                \"resources\", \"tray\", \"clock\"]\n[resources]\ninterval = 1\n";
    let (_sway, _hypr, d) = start("tray-startup", 3, &bus, Some(&session), Some(toml), PwDump::Silent);
    let _items = populate(&d, &session);
    std::thread::sleep(TRAY_SETTLE);
    let kb = d.pss_kb();
    eprintln!("startup PSS, every module, 10 tray items, 3 outputs: {kb} KB");
    assert!(kb < STARTUP_MAX_KB, "{kb} KB >= 15 MB with the tray populated — report it, never raise: {kb}");
}
