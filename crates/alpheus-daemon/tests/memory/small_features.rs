use super::*;
use std::fmt::Write as _;

/// `NOTIFY_BAR` plus what the battery alerts, rules and timed do-not-disturb add to the configuration: 32 rules, four battery
/// thresholds and `dnd_while_sharing`, with `battery` and `privacy` in `modules` for the last two.
const SMALL_BASE_BAR: &str = "modules = [\"workspaces\", \"window\", \"notifications\", \"battery\", \"privacy\", \"clock\"]\n";

fn small_features_bar() -> String {
    let rules: String = (0..32).fold(String::new(), |mut out, i| {
        let _ = write!(out, "[[notifications.rules]]\napp = \"Chatty app {i}\"\naction = \"mute\"\n");
        out
    });
    format!("{SMALL_BASE_BAR}[battery]\nwarn = [30, 20, 10, 5]\n[notifications]\ndnd_while_sharing = true\n{rules}")
}

/// The rules, the battery thresholds and the option cost nothing at start (3
/// outputs, each bar on a daemon of its own, the server answering); nor does a `[wallpaper]` on an
/// empty folder with nothing remembered (nothing is listed or started until a pick or `next`).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn small_features_cost_nothing_at_start() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("small-cost");
    let mut kb = Vec::new();
    let cases = [
        ("small-cost-a", SMALL_BASE_BAR.to_string(), false),
        ("small-cost-b", small_features_bar(), false),
        ("small-cost-c", SMALL_BASE_BAR.to_string(), true),
    ];
    for (name, toml, wallpaper) in cases {
        let session = PrivateBus::start(&format!("{name}-session"));
        let sway = Sway::start(name, 3);
        let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
        // An empty folder: nothing remembered, no `next`, so nothing to draw but the colour.
        let launcher_toml = wallpaper.then(|| {
            let walls = sway.runtime.join("walls");
            std::fs::create_dir_all(&walls).unwrap();
            format!("[wallpaper]\ndir = {:?}\n", walls.display().to_string())
        });
        let d = start_daemon_with(
            &sway,
            &DaemonOptions {
                bar_toml: Some(&toml),
                launcher_toml: launcher_toml.as_deref(),
                system_bus: Some(&bus.address),
                session_bus: Some(&session.address),
                pw_dump: PwDump::Silent,
                ..DaemonOptions::default()
            },
        );
        assert!(d.wait_for("bar placed on HEADLESS-3", DELAY), "{:?}", d.log());
        wait_for_the_notification_server(&session);
        std::thread::sleep(TRAY_SETTLE);
        assert_eq!(d.count("wallpaper:"), 0, "nothing applied or refused at start: {:?}", d.log());
        kb.push((d.pss_kb(), d.anonymous_kb()));
    }
    let ((pss_base, base), (pss_with, with), (pss_wall, wall)) = (kb[0], kb[1], kb[2]);
    eprintln!(
        "notification-rules at start (KB): PSS {pss_base} notifications, battery and privacy alone, {pss_with} with 32 rules, 4 thresholds and dnd_while_sharing; anonymous {base} and {with}"
    );
    eprintln!("wallpaper on an empty folder at start (KB): PSS {pss_wall} against {pss_base}; anonymous {wall} against {base}");
    // Anonymous memory, not PSS: the bar's shm pool (a `memfd:smithay-client-toolkit` mapping) reads
    // 112 KB or 220 KB at the same point, depending on whether a second frame buffer was drawn by
    // the time of the reading, which moves PSS by about 108 KB on either daemon; `Anonymous:` holds
    // the heap the configuration allocates and neither the pool nor the file pages.
    assert!(with <= base + 128, "{with} KB vs {base} KB anonymous: more than 128 KB for configuration alone — report, never raise");
    assert!(wall <= base + 128, "{wall} KB vs {base} KB anonymous: more than 128 KB for an idle [wallpaper] — report, never raise");
}

/// One cycle of a launcher box with `typed` typed: open by `request`, the text typed, closed by a
/// typed Escape; the n-th of each. The open reading is taken while the box is still up (one wtype
/// process keeps its virtual keyboard from the typing through the Escape, as in
/// `launcher_open_close_cycles_no_growth`). Returns what was read open: whole PSS, the daemon's
/// anonymous memory and its shm pools.
fn typed_cycle(sway: &Sway, d: &Daemon, n: usize, request: &Request, typed: &str) -> Reading {
    assert_eq!(launcher(sway, request), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(sway, &["-s", "300", typed, "-s", "3000", "-k", "Escape"]);
    std::thread::sleep(Duration::from_millis(1500));
    let open = Reading::of(d);
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for_count("launcher closed (escape)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    open
}

/// Whole PSS, `Pss_Anon` and the shm pools' PSS, KB, read together.
#[derive(Clone, Copy)]
struct Reading {
    pss: u64,
    anon: u64,
    shm: u64,
}

impl Reading {
    fn of(d: &Daemon) -> Reading {
        let (pss, shm) = d.pss_and_shm_kb();
        Reading { pss, anon: d.pss_anon_kb(), shm }
    }
}

/// What the open box may cost over the warmed closed one, KB.
pub(super) enum OpenBound {
    /// Whole PSS.
    Total(u64),
    /// The daemon's anonymous memory, and the shm pools apart: the box's pixel buffers, which the
    /// compositor maps too and which go with the box.
    Split { anon: u64, shm: u64 },
}

/// One launcher box's own bounds, KB: the warm-up's over cold (`None`: printed only), open over
/// closed, closed again over closed.
pub(super) struct BoxBounds {
    pub(super) warm_up: Option<u64>,
    pub(super) open: OpenBound,
    pub(super) again: u64,
}

/// The four typed boxes' open bound (calculator, `:face`, `:fleche` with and without a Nerd Font):
/// the box, sized like the Tools menu's since the command panel's box (106 × 30 cells at most), has
/// pixel buffers of about 1.8 MB, while the daemon's own memory grows by +188…+528 KB (smaps,
/// pc-simu, 2026-12-20). Owner's go, 2026-12-20, in place of a 1,536 KB bound on whole PSS set for
/// the 60 × 15 box.
const TYPED_OPEN: OpenBound = OpenBound::Split { anon: 768, shm: 2048 };

/// A launcher box opened by `request` with `typed` typed, then closed (a typed Escape): the box's
/// cost, and nothing kept once it is gone. The first open of any launcher box warms file-backed
/// pages (code, fonts) and the glyph cache once (+0.4-0.7 MB, measured for a plain Toggle with the
/// same typing too), so `closed` is read after one warm-up cycle; the first cycle's figures are
/// printed.
fn typed_box_pss(name: &str, label: &str, request: &Request, typed: &str, bar_toml: Option<&str>, bounds: &BoxBounds) {
    typed_box_pss_with(name, label, request, typed, bar_toml, bounds, false);
}

/// `typed_box_pss`, with the recent files' fixtures present when `recent`.
pub(super) fn typed_box_pss_with(
    name: &str,
    label: &str,
    request: &Request,
    typed: &str,
    bar_toml: Option<&str>,
    bounds: &BoxBounds,
    recent: bool,
) {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start(name);
    let (sway, _hypr, d) = start_launcher_with(name, &bus, bar_toml, &many_apps(), None, recent);
    std::thread::sleep(Duration::from_secs(3));
    let cold = d.pss_kb();
    let first_open = typed_cycle(&sway, &d, 1, request, typed).pss;
    let warmed = Reading::of(&d);
    let closed = warmed.pss;
    let open = typed_cycle(&sway, &d, 2, request, typed);
    let again = d.pss_kb();
    let (anon_cost, shm_cost) = (open.anon.saturating_sub(warmed.anon), open.shm.saturating_sub(warmed.shm));
    eprintln!(
        "{label} PSS (KB): cold {cold}, first open {first_open}, warmed closed {closed} (+{} the warm-up), open with {typed} {} (+{}: anonymous +{anon_cost}, shm pools +{shm_cost}), closed again {again}",
        closed.saturating_sub(cold),
        open.pss,
        open.pss.saturating_sub(closed)
    );
    if let Some(max) = bounds.warm_up {
        assert!(closed <= cold + max, "closed after the warm-up {closed} KB vs cold {cold} KB: more than {max} KB — report, never raise");
    }
    match bounds.open {
        OpenBound::Total(max) => {
            let cost = open.pss.saturating_sub(closed);
            assert!(cost <= max, "open costs {cost} KB > {max} KB — report, never raise");
        }
        OpenBound::Split { anon, shm } => {
            assert!(anon_cost <= anon, "open costs {anon_cost} KB anonymous > {anon} KB — report, never raise");
            assert!(shm_cost <= shm, "open costs {shm_cost} KB of shm pools > {shm} KB: more than the box's buffers");
        }
    }
    assert!(again <= closed + bounds.again, "closed again {again} KB vs {closed} KB before: more than {} KB kept", bounds.again);
}

/// `--calc` opened with `6*7` typed, then closed (a typed Escape): the box's
/// cost, and nothing kept once it is gone. The first open of any launcher box warms file-backed
/// pages (code, fonts) and the glyph cache once (+0.4-0.7 MB, measured for a plain Toggle with the
/// same typing too), so, as in `launcher_open_close_cycles_no_growth`, `closed` is read after one
/// warm-up cycle; the first cycle's figures are printed.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_calc_pss_open_and_closed() {
    typed_box_pss("calc-cost", "calculator", &Request::Calc, "6*7", None, &BoxBounds { warm_up: Some(768), open: TYPED_OPEN, again: 256 });
}

/// A do-not-disturb with an end an hour away is one armed timer and nothing
/// else: the loop sleeps, as it does with an untimed one.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_a_timed_dnd() {
    const REST: Duration = Duration::from_secs(10);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("dnd-rest");
    let session = PrivateBus::start("dnd-rest-session");
    let sway = Sway::start("dnd-rest", 1);
    let state = sway.runtime.join("state/alpheus");
    std::fs::create_dir_all(&state).unwrap();
    // Owner only, as the daemon insists on (it reads a state directory open to others as off).
    for dir in [state.parent().unwrap(), state.as_path()] {
        std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    }
    let end = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() + 3600;
    std::fs::write(state.join("dnd"), format!("until {end}\n")).unwrap();
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(NOTIFY_BAR),
            system_bus: Some(&bus.address),
            session_bus: Some(&session.address),
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bell: dnd on", DELAY), "{:?}", d.log());
    wait_for_the_notification_server(&session);
    std::thread::sleep(TRAY_SETTLE);
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "a timed do-not-disturb");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest with a timed do-not-disturb (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s with a timed do-not-disturb");
    assert!(delta <= 8, "{delta} wake-ups in 10 s");
}

/// After `--calc`, a typed query and an Escape: no timer, watch or repeat left.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_calc_cycle() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("calc-rest");
    let (sway, _hypr, d) = start_launcher("calc-rest", &bus, Some(AT_REST_NO_RESOURCES), &[], None);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(launcher(&sway, &Request::Calc), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 1, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "6*7", "-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for_count("launcher closed (escape)", 1, DELAY), "{:?}", d.log());
    // Past the key repeat's one firing and the scan thread.
    std::thread::sleep(Duration::from_secs(3));
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after a calculator cycle");
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after a calculator cycle (5 s): {main_delta}");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s after a calculator cycle");
}

/// The keyboard the launcher binds stays bound after it closes (the Compose table is parsed once):
/// with a keyboard on the seat, no timer, watch or event wakes the loop at rest after a cycle.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_the_launcher_keyboard_kept() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kept-kb-rest");
    let (sway, _hypr, d) = start_launcher("kept-kb-rest", &bus, Some(AT_REST_NO_RESOURCES), &[], None);
    let _keyboard = sway.keyboard();
    std::thread::sleep(Duration::from_secs(2));
    for n in 1..=2 {
        cycle(&sway, &d, n);
    }
    assert_eq!(d.count("keyboard kept"), 2, "the keyboard must be kept at each close: {:?}", d.log());
    assert_eq!(d.count("keyboard released"), 0, "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(3));
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "with the keyboard kept");
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest with the launcher's keyboard kept (5 s): {main_delta}");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s with the keyboard kept");
}

/// The kept keyboard is dropped when the compositor sends it a keymap while nothing wants it (a
/// second keyboard became the seat's active one): SCTK compiles that keymap, so one compile at most,
/// then the keyboard and its parsed table go, and the loop rests again.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn a_keymap_change_releases_the_kept_launcher_keyboard() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kept-kb-keymap");
    let (sway, _hypr, d) = start_launcher("kept-kb-keymap", &bus, Some(AT_REST_NO_RESOURCES), &[], None);
    let _keyboard = sway.keyboard();
    std::thread::sleep(Duration::from_secs(2));
    cycle(&sway, &d, 1);
    assert_eq!(d.count("keyboard kept"), 1, "{:?}", d.log());
    assert_eq!(d.count("keyboard released"), 0, "{:?}", d.log());
    // A second virtual keyboard types once: the seat's active keyboard changes, wlroots sends the keymap.
    assert!(wtype(&sway, &["-s", "300", "-k", "Shift_L"]).success());
    assert!(d.wait_for("keyboard released", DELAY), "the keymap change kept the keyboard: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(3)); // the virtual keyboard going settles
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the kept keyboard's release");
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after the keymap release (5 s): {main_delta}");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s after the keymap release");
}

/// Quick notes: a daemon on the headless sway (the backend the notes tests use), the bar reduced to
/// the three base modules, the launcher socket ready; a private state directory (the harness's).
fn notes_daemon(name: &str) -> (Sway, Daemon) {
    notes_daemon_seeded(name, |_| {})
}

/// `notes_daemon`, with `seed` run on the private state directory (`<runtime>/state/alpheus`, 0700)
/// before the daemon starts.
fn notes_daemon_seeded(name: &str, seed: impl FnOnce(&Path)) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let dir = sway.runtime.join("state/alpheus");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    seed(&dir);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(AT_REST_NO_RESOURCES), backend: Backend::Sway, ..DaemonOptions::default() },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, d)
}

/// One `--notes` cycle: open, 2,000 characters typed, closed by a typed Escape; the n-th of each.
/// The open reading is taken with the pad up and the text in it (one wtype process keeps its
/// virtual keyboard through the Escape, as in `typed_cycle`). Returns the open reading.
fn notes_cycle(sway: &Sway, d: &Daemon, n: usize) -> u64 {
    assert_eq!(launcher(sway, &Request::Notes), Reply::Done);
    assert!(d.wait_for_count("notes shown on", n, DELAY), "{:?}", d.log());
    let text = "lorem ipsum ".repeat(2000 / 12 + 1);
    let text = &text[..2000];
    let typing = wtype_spawn(sway, &["-s", "300", text, "-s", "3000", "-k", "Escape"]);
    std::thread::sleep(Duration::from_millis(3500));
    let open = d.pss_kb();
    assert_eq!(d.count("notes closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    let status = typing.wait().unwrap();
    assert!(status.success(), "wtype: {status:?}, {:?}", d.log());
    assert!(d.wait_for_count("notes closed (escape)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    open
}

/// Quick notes: the pad open with 2,000 characters typed, then closed. As for the calculator, the
/// first open warms code and font pages once, so `closed` is read after one warm-up cycle. Total
/// PSS moves with what other processes share and with the page cache's fault-around (a cold read
/// varied 7.5-8.4 MB at the same closed figure on one boot), so the bounds are on the daemon's
/// anonymous memory (heap, stacks), and PSS and its file-backed share are printed.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_pss_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let (sway, d) = notes_daemon("notes-cost");
    notes_open_and_closed(&sway, &d, "notes");
}

/// Quick notes with nine tabs of 2,000 characters each on disk and the state file on the last: the
/// same cycles and bounds as the one-tab test (the tab list is read at the open and dropped with
/// the pad), and the open time of each cycle printed from the log (as the one-tab test does).
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_tabs_pss_open_and_closed() {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    require_release(cfg!(debug_assertions));
    let (sway, d) = notes_daemon_seeded("notes-tabs-cost", |dir| {
        let text = "lorem ipsum ".repeat(2000 / 12 + 1);
        let put = |name: &str, body: &str| {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join(name)).unwrap();
            f.write_all(body.as_bytes()).unwrap();
        };
        put("notes.txt", &text[..2000]);
        for k in 2..=9 {
            put(&format!("notes-{k}.txt"), &text[..2000]);
        }
        put("notes-tab", "9\n");
    });
    notes_open_and_closed(&sway, &d, "notes tabs");
}

/// The body of the two notes memory tests; `label` heads the printed figures.
fn notes_open_and_closed(sway: &Sway, d: &Daemon, label: &str) {
    std::thread::sleep(Duration::from_secs(3));
    let read = |d: &Daemon| (d.pss_kb(), d.anonymous_kb(), d.file_pss_kb());
    let cold = read(d);
    let first_open = notes_cycle(sway, d, 1);
    let closed = read(d);
    let (_, closed_pools) = d.pss_and_shm_kb();
    let open_pss = notes_cycle(sway, d, 2);
    let again = read(d);
    let (_, again_pools) = d.pss_and_shm_kb();
    eprintln!(
        "{label} PSS (KB): cold {}, first open {first_open}, warmed closed {}, open with 2,000 characters {open_pss}, closed again {}",
        cold.0, closed.0, again.0
    );
    eprintln!(
        "{label} anonymous (KB): cold {}, warmed closed {}, closed again {} ({:+}); file-backed PSS: cold {}, closed {}, again {}",
        cold.1,
        closed.1,
        again.1,
        again.1 as i64 - closed.1 as i64,
        cold.2,
        closed.2,
        again.2
    );
    assert!(
        closed.1 <= cold.1 + 768,
        "closed after the warm-up {} KB anon vs cold {} KB: more than 768 KB — report, never raise",
        closed.1,
        cold.1
    );
    assert!(open_pss <= closed.0 + 1536, "open costs {} KB PSS: more than 1.5 MB — report, never raise", open_pss.saturating_sub(closed.0));
    assert!(again.1 <= closed.1 + 256, "closed again {} KB anon vs {} KB before: more than 256 KB kept", again.1, closed.1);
    // The shm pools alone (as for Wi-Fi and Bluetooth): the pad's own pool goes with it.
    for line in d.log().iter().filter(|l| l.contains("notes shown on")) {
        eprintln!("{label}: {line}");
    }
    eprintln!("{label} shm pools (KB): warmed closed {closed_pools}, closed again {again_pools}");
    assert!(again_pools <= closed_pools + 64, "the pools closed again {again_pools} KB vs {closed_pools} KB: the pad's pool kept");
}

/// Quick notes: after a cycle, then with the pad open and saved: no timer, watch or repeat left
/// (SCTK's key-repeat timer fires once about 0.6 s after a key press, so each rest window starts
/// past it; the first still opens within 1.3 s of the close, so a stray save timer always shows).
/// The open window is closed by the verb after it, never by a key: a typed Escape scheduled ahead
/// landed inside the window whenever the minute check slept, and the wtype process
/// stays alive through it (its keyboard leaving would close the pad as `focus lost`).
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn at_rest_no_wakeups_after_notes() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let (sway, d) = notes_daemon("notes-rest");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(launcher(&sway, &Request::Notes), Reply::Done);
    assert!(d.wait_for_count("notes shown on", 1, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "hello pad", "-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for_count("notes closed (escape)", 1, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(1100));
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after a notes cycle");
    let closed_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after a notes cycle (5 s): {closed_delta}");
    assert_eq!(closed_delta, 0, "{closed_delta} loop-thread wake-ups in 5 s after a notes cycle");

    // Open, one key, the save fires 2 s later: the pad stays open and saved, still asleep.
    assert_eq!(launcher(&sway, &Request::Notes), Reply::Done);
    assert!(d.wait_for_count("notes shown on", 2, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(&sway, &["-s", "300", "x", "-s", "120000"]);
    // The save has fired once the file holds the pad's text (a loaded machine delays the key and
    // the timer, so waiting a fixed time would put one of them inside the window); then past SCTK's
    // one repeat firing.
    let file = sway.runtime.join("state/alpheus/notes.txt");
    let t = Instant::now();
    while !std::fs::read_to_string(&file).unwrap_or_default().ends_with('x') {
        assert!(t.elapsed() < Duration::from_secs(10), "no autosave: {:?}", d.log());
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(1500));
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "with the notes pad open and saved");
    let open_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest with the pad open and saved (5 s): {open_delta}");
    assert_eq!(d.count("notes closed ("), 1, "still open: {:?}", d.log());
    assert_eq!(open_delta, 0, "{open_delta} loop-thread wake-ups in 5 s with the pad open and saved: {:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Notes), Reply::Done);
    assert!(d.wait_for("notes closed (toggle)", DELAY), "{:?}", d.log());
    drop(typing);
}

/// Launcher 2: the `:` prefix (the emoji table, 1,906 entries in the binary's read-only data) typed
/// as `:face`, then closed. As for the calculator, `closed` is read after one warm-up cycle.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_prefixes_pss_open_and_closed() {
    typed_box_pss("prefix-cost", "prefixes", &Request::Toggle, ":face", None, &BoxBounds { warm_up: None, open: TYPED_OPEN, again: 256 });
}

/// Launcher 2: `:fleche` over the symbol tables with a bar.toml whose fonts hold no Nerd Font (the
/// Nerd table is never read). The tables are `.rodata`: the open costs the pages the search touches,
/// file-backed. Same bounds as `:face`; a failing bound is reported, never raised.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_symbols_pss_without_nerd() {
    let no_nerd = "[font]\nfamily = \"DejaVu Sans Mono\"\nfallback = []\n";
    typed_box_pss(
        "symbols-plain",
        "symbols without Nerd",
        &Request::Toggle,
        ":fleche",
        Some(no_nerd),
        &BoxBounds { warm_up: None, open: TYPED_OPEN, again: 256 },
    );
}

/// The same with the default family, a Nerd Font: the Nerd table is searched too. Two tests, so a
/// bound that fails in the first still leaves the figures of the second.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_symbols_pss_with_nerd() {
    typed_box_pss(
        "symbols-nerd",
        "symbols with Nerd",
        &Request::Toggle,
        ":fleche",
        None,
        &BoxBounds { warm_up: None, open: TYPED_OPEN, again: 256 },
    );
}

/// Launcher 2: the window switcher with three windows, opened by `--windows` and stepped (a
/// repeated `--windows` while it is open), then closed by a typed Escape: nothing kept, and the
/// loop sleeps after. Each step draws at once, and with both buffers still held by
/// the compositor a launcher that allocated a third would double the box's SlotPool (20
/// unpaced steps: pools' PSS 56 → 2,654 KB). A draw with no free buffer waits for a release instead:
/// the pools stay at the box's two frames (`pool_size`, from the box's size in the "launcher
/// shown" line), paced (~100 ms apart) and back to back alike. The pools are bounded by their mapped
/// size (exact; their PSS moves as the compositor maps them, printed only) and the daemon's own
/// memory (PSS − pools' PSS) apart.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn windows_switcher_pss_and_rest() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("windows-cost", 1);
    let _windows: Vec<_> = ["a", "b", "c"]
        .iter()
        .map(|n| common::sway_client::TestWindow::open(&sway, &format!("alpheus-{n}"), &format!("Fixture {n}")))
        .collect();
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(AT_REST_NO_RESOURCES), backend: Backend::Sway, ..DaemonOptions::default() },
    );
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(3)); // the tree read, the bar settled
    let step = || assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    // (PSS, pools' PSS, pools' mapped size) in KB.
    let read = || {
        let (pss, pools) = d.pss_and_shm_kb();
        (pss, pools, d.shm_size_kb())
    };
    // Opens, waits past the open's debounce (a `--windows` inside it is ignored), then steps paced
    // and back to back.
    let cycle = |n: usize| {
        step();
        assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
        std::thread::sleep(Duration::from_millis(300));
        for _ in 0..20 {
            step();
            std::thread::sleep(Duration::from_millis(100));
        }
        let paced = read();
        for _ in 0..20 {
            step();
        }
        std::thread::sleep(Duration::from_millis(300)); // the last step drawn
        let unpaced = read();
        assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
        assert!(d.wait_for_count("launcher closed (escape)", n, DELAY), "{:?}", d.log());
        std::thread::sleep(Duration::from_secs(2));
        (paced, unpaced)
    };
    let cold = d.pss_kb();
    let first = cycle(1);
    let (closed, closed_pools, closed_size) = read();
    let (paced, unpaced) = cycle(2);
    let again = d.pss_kb();
    let (w, h) = d.last_launcher_box_px().expect("the box's size in the log");
    let frames = (2 * w * h * 4).div_ceil(1024);
    let own = |(pss, pools, _): (u64, u64, u64)| pss.saturating_sub(pools);
    let closed_own = closed.saturating_sub(closed_pools);
    eprintln!(
        "window switcher PSS (KB): cold {cold}, first open paced {} unpaced {}, warmed closed {closed} (own {closed_own}, pools {closed_pools}, \
         mapped {closed_size}), the box's two frames {frames}; paced: own {} (+{}), pools {} (+{}), mapped {} (+{}); back to back: own {} \
         (+{}), pools {} (+{}), mapped {} (+{}); closed again {again}",
        first.0.0,
        first.1.0,
        own(paced),
        own(paced).saturating_sub(closed_own),
        paced.1,
        paced.1.saturating_sub(closed_pools),
        paced.2,
        paced.2.saturating_sub(closed_size),
        own(unpaced),
        own(unpaced).saturating_sub(closed_own),
        unpaced.1,
        unpaced.1.saturating_sub(closed_pools),
        unpaced.2,
        unpaced.2.saturating_sub(closed_size),
    );
    assert!(frames > 0, "a box of {w}×{h} px");
    for (what, reading) in [("paced", paced), ("back to back", unpaced)] {
        assert!(own(reading) <= closed_own + 512, "{what}: own memory {} KB over closed {closed_own} KB + 512", own(reading));
        assert!(
            reading.2 <= closed_size + frames + 64,
            "{what}: pools mapped {} KB over closed {closed_size} KB + the box's two frames {frames} KB + 64",
            reading.2
        );
    }
    // The pages too: a burst touches no more of the pools than paced steps (a third buffer would).
    assert!(unpaced.1 <= paced.1 + 64, "back to back: pools' PSS {} KB over paced {} KB + 64", unpaced.1, paced.1);
    assert!(again <= closed + 256, "closed again {again} KB vs {closed} KB before: more than 256 KB kept");
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the window switcher");
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after the window switcher (5 s): {main_delta}");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s after the window switcher");
}

/// `[hooks]` with every key set to the recording stub.
fn all_hooks() -> String {
    let keys: String = alpheus_daemon::features::hooks::HookId::ALL.iter().fold(String::new(), |mut out, id| {
        let _ = writeln!(out, "{} = [\"hook-rec\"]", id.key());
        out
    });
    format!("[hooks]\n{keys}")
}

/// A one-output daemon on `bar_toml` with the stub `hook-rec` in its PATH (the hooks' only command).
fn hooks_start(name: &str, bus: &PrivateBus, bar_toml: &str) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    fake_env_recorder(&sway, "hook-rec");
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(bar_toml), system_bus: Some(&bus.address), pw_dump: PwDump::Silent, ..DaemonOptions::default() },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    (sway, hypr, d)
}

/// The quiet window behind it (`hooks::QUIET`), then `--dnd toggle` five times, 3.1 s apart (each
/// runs its hook), then twenty back to back (at most five more run, the rest are throttled).
fn hooks_burst(sway: &Sway, d: &Daemon) {
    std::thread::sleep(alpheus_daemon::features::hooks::QUIET + Duration::from_millis(500));
    let toggle = || assert_eq!(launcher(sway, &Request::Dnd(DndVerb::Toggle)), Reply::Done, "{:?}", d.log());
    for _ in 0..5 {
        toggle();
        std::thread::sleep(Duration::from_millis(3100));
    }
    for _ in 0..20 {
        toggle();
    }
}

/// What a daemon holds in memory of its own: its PSS without the shm pools, and its anonymous memory
/// (smaps_rollup `Anonymous:`: the heap and stacks, never a file's pages or a shm pool).
#[derive(Clone, Copy, Debug)]
struct Own {
    pss: u64,
    anon: u64,
}

fn own_memory(d: &Daemon) -> Own {
    let (total, pools) = d.pss_and_shm_kb();
    let rollup = std::fs::read_to_string(format!("/proc/{}/smaps_rollup", d.pid())).unwrap();
    let anon =
        rollup.lines().find_map(|l| l.strip_prefix("Anonymous:")).and_then(|v| v.split_whitespace().next()).unwrap().parse().unwrap();
    Own { pss: total - pools, anon }
}

/// One daemon alone (shared libraries are counted proportionally to the processes mapping them): its
/// memory at start and after `hooks_burst`, with the smaps split of both.
fn hooks_run(name: &str, bus: &PrivateBus, bar_toml: &str) -> ((Own, Own), (String, String), Daemon) {
    let (sway, _hypr, d) = hooks_start(name, bus, bar_toml);
    std::thread::sleep(TRAY_SETTLE);
    let (start, split_start) = (own_memory(&d), smaps_breakdown(&d));
    hooks_burst(&sway, &d);
    std::thread::sleep(Duration::from_secs(1)); // the last hook's process has ended
    ((start, own_memory(&d)), (split_start, smaps_breakdown(&d)), d)
}

/// Eleven hooks set cost nothing at start (the default modules, one output, back to
/// back with the same bar without `[hooks]`), and a burst of fires keeps nothing: five paced runs,
/// then twenty back to back (some run, the rest are throttled; the count is not asserted here, the
/// bucket's own test is the end-to-end one). Both bounds are on the anonymous memory: the PSS
/// without the shm pools is printed too, but the font file's and the binary's pages in it move by
/// ±200 KB between two identical daemons on a machine that is doing other work (measured: the same
/// burst read −215 and +163 KB on the font file alone), which says nothing about what hooks keep.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn hooks_pss_at_start_and_after_fires() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("hooks-start");
    let _workstation = Workstation::serve(&bus);
    let (plain, plain_split, _) = hooks_run("hooks-start-0", &bus, "");
    let ((with, after), split, d) = hooks_run("hooks-start-1", &bus, &all_hooks());
    eprintln!(
        "hooks own memory (KB, PSS without the pools / anonymous): without [hooks] {}/{} at start, {}/{} after the same burst; with eleven set {}/{} at start (+{}/+{}), {}/{} after the burst (+{}/+{} over start); {} hook: dnd lines, {} throttled",
        plain.0.pss,
        plain.0.anon,
        plain.1.pss,
        plain.1.anon,
        with.pss,
        with.anon,
        with.pss.saturating_sub(plain.0.pss),
        with.anon.saturating_sub(plain.0.anon),
        after.pss,
        after.anon,
        after.pss.saturating_sub(with.pss),
        after.anon.saturating_sub(with.anon),
        d.count("hook: dnd"),
        d.count("hook: dnd throttled"),
    );
    eprintln!("hooks smaps without: {} -> {}; with: {} -> {}", plain_split.0, plain_split.1, split.0, split.1);
    assert!(
        with.anon <= plain.0.anon + 128,
        "{} KB anonymous vs {} KB: more than 128 KB for configuration alone — report, never raise",
        with.anon,
        plain.0.anon
    );
    assert!(
        after.anon <= with.anon + 64,
        "{} KB anonymous after the burst vs {} KB at start: more than 64 KB kept — report, never raise",
        after.anon,
        with.anon
    );
}

/// After the burst nothing is left armed (no repeating timer, no watch): no
/// loop-thread and no whole-daemon wake-up in 5 s, the window starting within a second of the last
/// toggle.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_hooks() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("hooks-rest");
    let _workstation = Workstation::serve(&bus);
    let toml = format!("modules = [{}, \"notifications\"]\n{}", resting_modules!(), all_hooks());
    let (sway, _hypr, d) = hooks_start("hooks-rest", &bus, &toml);
    assert!(d.wait_for("hook: started", DELAY), "{:?}", d.log());
    // The burst takes ~20 s and the rest window must start within a second of its end: the whole
    // sequence fits one minute, so the clock never ticks inside the window.
    away_from_the_minute(Duration::from_secs(30));
    hooks_burst(&sway, &d);
    std::thread::sleep(Duration::from_millis(300));
    displays_rest(&d, REST, "after the hooks' burst");
}
