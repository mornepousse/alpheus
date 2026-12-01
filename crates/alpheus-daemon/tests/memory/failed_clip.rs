use super::*;

// ---- The failed-units module. Two private buses, each with a
// `FakeSystemd` (the system and the user manager), as the headless tests. ----

const FAILED_ON: &str = "modules = [\"workspaces\", \"window\", \"failed\", \"clock\"]\n";
const FAILED_OFF: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";

/// A daemon, the workstation's services and a `FakeSystemd` on the system bus; with `session`, a
/// second private bus with the user manager's. Dropped in the order the fields are written (the
/// daemon first, then the fakes, then the buses).
struct FailedRig {
    d: Daemon,
    usr: Option<FakeSystemd>,
    sys: FakeSystemd,
    ws: Workstation,
    sway: Sway,
    _hypr: FakeHyprland,
    _user_bus: PrivateBus,
    _sys_bus: PrivateBus,
}

/// `wait`: the counts were read before returning (the module is on), else only a 3 s settle.
fn failed_rig(name: &str, toml: &str, system: u32, user: u32, session: bool, wait: bool) -> FailedRig {
    let sys_bus = PrivateBus::start(&format!("{name}-sys"));
    let user_bus = PrivateBus::start(&format!("{name}-user"));
    let ws = Workstation::serve(&sys_bus);
    let sys = FakeSystemd::serve(&sys_bus, system);
    let usr = session.then(|| FakeSystemd::serve(&user_bus, user));
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(toml),
            system_bus: Some(&sys_bus.address),
            session_bus: session.then_some(user_bus.address.as_str()),
            pw_dump: PwDump::Silent,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    if wait {
        sys.wait_until("the system count read", |s| s.calls("Get") >= 1);
        if let Some(usr) = &usr {
            usr.wait_until("the user count read", |s| s.calls("Get") >= 1);
        }
    }
    std::thread::sleep(TRAY_SETTLE);
    FailedRig { d, usr, sys, ws, sway, _hypr: hypr, _user_bus: user_bus, _sys_bus: sys_bus }
}

/// The daemon's open sockets (Wayland, the launcher's, each D-Bus link, the notify and wake pairs).
fn sockets(d: &Daemon) -> usize {
    std::fs::read_dir(format!("/proc/{}/fd", d.pid()))
        .unwrap()
        .flatten()
        .filter(|e| std::fs::read_link(e.path()).is_ok_and(|l| l.to_string_lossy().starts_with("socket:")))
        .count()
}

/// PSS, anonymous PSS, threads and sockets at the settled start.
fn start_figures(r: &FailedRig) -> (u64, u64, usize, usize) {
    (r.d.pss_kb(), r.d.pss_anon_kb(), r.d.threads(), sockets(&r.d))
}

/// The default bar, then the same list with and without `failed`, at start, count 0 on both
/// managers, with `subscribe` stated each way (it defaults to true): PSS printed, the anonymous
/// memory bounded (+ 256 KB), threads and sockets printed (does a bar without a session bus, or
/// with one, open a link it did not before?).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_module_pss_at_start() {
    require_release(cfg!(debug_assertions));
    let off = failed_rig("failed-start-off", FAILED_OFF, 0, 0, true, false);
    let off_figures = start_figures(&off);
    drop(off);
    let unsubscribed = format!("{FAILED_ON}[failed]\nsubscribe = false\n");
    let subscribed = format!("{FAILED_ON}[failed]\nsubscribe = true\n");
    let on = failed_rig("failed-start-on", &unsubscribed, 0, 0, true, true);
    let on_figures = start_figures(&on);
    let both_read = (on.sys.calls("Get"), on.usr.as_ref().map(|u| u.calls("Subscribe")), on.sys.calls("Subscribe"));
    drop(on);
    let sub = failed_rig("failed-start-sub", &subscribed, 0, 0, true, true);
    let sub_figures = start_figures(&sub);
    let sub_subscribed = (sub.sys.subscribers(), sub.usr.as_ref().map(|u| u.subscribers()));
    drop(sub);
    let no_session = failed_rig("failed-start-nosession", &unsubscribed, 0, 0, false, true);
    let no_session_figures = start_figures(&no_session);
    drop(no_session);
    eprintln!(
        "failed module at start (PSS KB, Pss_Anon KB, threads, sockets): without {off_figures:?}; with, count 0 on both, subscribe false \
         {on_figures:?} (system Get calls, user and system Subscribe calls: {both_read:?}); subscribe true {sub_figures:?} \
         (subscribers system, user: {sub_subscribed:?}); subscribe false, no session bus {no_session_figures:?}"
    );
    assert_eq!(both_read.1.unwrap_or(0) + both_read.2, 0, "subscribe = false: no Subscribe call");
    assert_eq!(sub_subscribed, (1, Some(1)), "subscribe = true: one Subscribe on each manager");
    for (what, figures) in [("subscribe false", on_figures), ("subscribe true", sub_figures)] {
        assert!(
            figures.1 <= off_figures.1 + 256,
            "the module costs {} KB of anonymous memory at start, {what} (bound 256)",
            figures.1.saturating_sub(off_figures.1)
        );
    }
}

/// The default bar (no `modules`, so `[failed]` at its defaults: `subscribe = true`, the base build
/// knowing no such table) at start, a system manager and a user manager at count 0 on
/// their buses: PSS, anonymous PSS, threads and sockets printed. The same test runs against a base
/// build (`ALPHEUS_DEMON_UNDER_TEST`), which has no failed module: the difference is what the
/// module's being in the default list costs.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn default_bar_at_start() {
    require_release(cfg!(debug_assertions));
    let r = failed_rig("default-start", "", 0, 0, true, false);
    let (pss, anon, threads, sockets) = start_figures(&r);
    eprintln!("the default bar at start: PSS {pss} KB, Pss_Anon {anon} KB, {threads} threads, {sockets} sockets");
    eprintln!("the default bar at start, PSS by mapping: {}", smaps_by_name(&r.d));
    assert!(pss < STARTUP_MAX_KB, "the default bar: {pss} KB >= 15 MB — report it, never raise");
    drop(r);
    // The same with no session bus at all: which links are the session bus's.
    let r = failed_rig("default-start-nosession", "", 0, 0, false, false);
    let (pss, anon, threads, sockets) = start_figures(&r);
    eprintln!("the default bar at start, no session bus: PSS {pss} KB, Pss_Anon {anon} KB, {threads} threads, {sockets} sockets");
}

/// Two managers failing, then twenty changes (each read), with `subscribe` on and off: the
/// anonymous memory stays within 64 KB of what it was at zero; PSS printed. Unsubscribed, each
/// change is followed by the verb (`alpheus-launch --failed-refresh`).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_module_shown_pss() {
    require_release(cfg!(debug_assertions));
    for subscribe in [true, false] {
        let toml = format!("{FAILED_ON}[failed]\nsubscribe = {subscribe}\n");
        let r = failed_rig(&format!("failed-shown-{subscribe}"), &toml, 0, 0, true, true);
        let usr = r.usr.as_ref().unwrap();
        if subscribe {
            r.sys.wait_until("the system subscription", |s| s.subscribers() == 1);
            usr.wait_until("the user subscription", |s| s.subscribers() == 1);
        }
        let change = |count: u32| {
            let (gs, gu) = (r.sys.calls("Get"), usr.calls("Get"));
            r.sys.set_failed(count);
            usr.set_failed(count);
            if !subscribe {
                assert_eq!(launcher(&r.sway, &Request::FailedRefresh), Reply::Done);
            }
            r.sys.wait_until("the system count read", |s| s.calls("Get") > gs);
            usr.wait_until("the user count read", |s| s.calls("Get") > gu);
            std::thread::sleep(Duration::from_millis(100));
        };
        let (pss0, anon0) = (r.d.pss_kb(), r.d.pss_anon_kb());
        change(2);
        std::thread::sleep(Duration::from_secs(1));
        let (pss_shown, anon_shown) = (r.d.pss_kb(), r.d.pss_anon_kb());
        for n in 0..20u32 {
            change(2 + n % 2);
        }
        std::thread::sleep(Duration::from_secs(1));
        let (pss_end, anon_end) = (r.d.pss_kb(), r.d.pss_anon_kb());
        eprintln!(
            "failed shown (subscribe {subscribe}): PSS {pss0} KB at 0, {pss_shown} KB with 2 failing (+{}), {pss_end} KB after 20 more changes (+{}); \
             Pss_Anon {anon0} -> {anon_shown} -> {anon_end} KB",
            pss_shown.saturating_sub(pss0),
            pss_end.saturating_sub(pss0)
        );
        assert!(
            anon_shown <= anon0 + 64,
            "subscribe {subscribe}: shown costs {} KB of anonymous memory (bound 64)",
            anon_shown.saturating_sub(anon0)
        );
        assert!(
            anon_end <= anon0 + 64,
            "subscribe {subscribe}: 20 changes cost {} KB of anonymous memory (bound 64)",
            anon_end.saturating_sub(anon0)
        );
        drop(r.ws);
    }
}

/// Five seconds at rest after start: no wake-up of the loop, of the D-Bus thread or of the whole
/// daemon, with `subscribe` on and off.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_failed_units() {
    require_release(cfg!(debug_assertions));
    for subscribe in [true, false] {
        let toml = format!("{FAILED_ON}[failed]\nsubscribe = {subscribe}\n");
        let r = failed_rig(&format!("failed-rest-{subscribe}"), &toml, 0, 0, true, true);
        const REST: Duration = Duration::from_secs(5);
        away_from_the_minute(REST);
        let (all, main, dbus, ticks) =
            (r.d.wakeups(), r.d.main_thread_wakeups(), r.d.thread_wakeups("D-Bus").expect("the D-Bus thread"), r.d.cpu_ticks());
        std::thread::sleep(REST);
        assert_no_spin(r.d.cpu_ticks() - ticks, REST, "the daemon with the failed module");
        let all = r.d.wakeups().saturating_sub(all);
        let main = r.d.main_thread_wakeups().saturating_sub(main);
        let dbus = r.d.thread_wakeups("D-Bus").unwrap().saturating_sub(dbus);
        eprintln!("wake-ups at rest with failed units (subscribe {subscribe}, 5 s): {all} whole daemon, {main} loop, {dbus} D-Bus thread");
        assert!(r.d.log().iter().all(|l| !l.contains("source down")), "every source up: {:?}", r.d.log());
        assert_eq!((all, main, dbus), (0, 0, 0), "subscribe {subscribe}: a wake-up at rest (whole, loop, D-Bus thread)");
    }
}

/// `subscribe = false`: the system count rides another domain's wake-up once a minute at most.
/// A real 61 s wait, then a battery change (one piggybacked read), then five seconds at rest: no
/// wake-up, the piggyback armed nothing. Slow: run with `--exact`.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop), 61 s wait: run with --exact"]
fn piggyback_costs_no_wakeup() {
    require_release(cfg!(debug_assertions));
    let toml = "modules = [\"workspaces\", \"window\", \"battery\", \"failed\", \"clock\"]\n[failed]\nsubscribe = false\n";
    let r = failed_rig("failed-piggyback", toml, 0, 0, true, true);
    // An early change is inside the minute since the first read: no read.
    let first = r.sys.calls("Get");
    r.ws.battery_changed();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(r.sys.calls("Get"), first, "a change within the minute rides nothing");
    std::thread::sleep(Duration::from_secs(61));
    r.ws.battery_changed();
    r.sys.wait_until("the piggybacked read", |s| s.calls("Get") > first);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(r.sys.calls("Get"), first + 1, "one piggybacked read, no more");
    const REST: Duration = Duration::from_secs(5);
    away_from_the_minute(REST);
    let (all, main, dbus, ticks) =
        (r.d.wakeups(), r.d.main_thread_wakeups(), r.d.thread_wakeups("D-Bus").expect("the D-Bus thread"), r.d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(r.d.cpu_ticks() - ticks, REST, "the daemon after a piggybacked read");
    let all = r.d.wakeups().saturating_sub(all);
    let main = r.d.main_thread_wakeups().saturating_sub(main);
    let dbus = r.d.thread_wakeups("D-Bus").unwrap().saturating_sub(dbus);
    eprintln!("wake-ups after a piggybacked read (5 s): {all} whole daemon, {main} loop, {dbus} D-Bus thread");
    assert_eq!((all, main, dbus), (0, 0, 0), "a wake-up at rest after the piggyback");
}

/// Clipboard history: a daemon on the headless sway with the history on and the three base modules.
fn clipboard_mem_daemon(name: &str) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let toml = format!("{AT_REST_NO_RESOURCES}[clipboard]\nenabled = true\n");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), backend: Backend::Sway, ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    assert!(d.wait_for("clipboard: ext-data-control-v1", DELAY), "{:?}", d.log());
    (sway, d)
}

/// The i-th distinct 4,000-byte text (fictional filler: a copy is never real data).
fn clip_text(i: usize) -> String {
    let mut text = format!("{i:05} {}", "clipboard filler ".repeat(240));
    text.truncate(4000);
    text
}

/// `n` copies from `first` on, each held until the selection is its text, plus 200 ms (the daemon
/// reads it), before its child goes.
fn clip_copies(sway: &Sway, first: usize, n: usize) {
    for i in first..first + n {
        let text = clip_text(i);
        let child = common::wl_copy(sway, &text, None, false);
        let start = Instant::now();
        while common::wl_paste(sway).as_deref() != Some(text.as_str()) {
            assert!(start.elapsed() < Duration::from_secs(5), "the selection never became copy {i}");
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(200));
        drop(child);
    }
}

/// One `--clipboard` cycle: open, an Escape typed after the reading, closed; the n-th of each.
/// Returns the reading with the box open.
fn clip_cycle(sway: &Sway, d: &Daemon, n: usize) -> u64 {
    assert_eq!(launcher(sway, &Request::Clipboard), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(sway, &["-s", "3000", "-k", "Escape"]);
    std::thread::sleep(Duration::from_millis(1500));
    let open = d.pss_kb();
    assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for_count("launcher closed (escape)", n, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    open
}

/// A full history (50 entries of 4,000 bytes), then 100 more copies
/// through it, then cleared. Bounds on `Anonymous:` (PSS moves with the page cache); both printed.
#[test]
#[ignore = "headless sway and wl-clipboard (nix develop)"]
fn clipboard_full_history() {
    require_release(cfg!(debug_assertions));
    let (sway, d) = clipboard_mem_daemon("clip-full");
    std::thread::sleep(Duration::from_secs(3));
    let rest = (d.anonymous_kb(), d.pss_kb());
    clip_copies(&sway, 0, 50);
    let full = (d.anonymous_kb(), d.pss_kb());
    clip_copies(&sway, 50, 100);
    let cycled = (d.anonymous_kb(), d.pss_kb());
    assert_eq!(launcher(&sway, &Request::ClipboardClear), Reply::Done);
    std::thread::sleep(Duration::from_secs(1));
    let cleared = (d.anonymous_kb(), d.pss_kb());
    eprintln!(
        "clipboard anonymous (KB): rest {}, full {} ({:+}), after 100 more {} ({:+}), cleared {}; PSS: rest {}, full {}, cycled {}, cleared {}",
        rest.0,
        full.0,
        full.0 as i64 - rest.0 as i64,
        cycled.0,
        cycled.0 as i64 - full.0 as i64,
        cleared.0,
        rest.1,
        full.1,
        cycled.1,
        cleared.1
    );
    assert!(full.0 <= rest.0 + 384, "full history {} KB anon vs rest {}: more than 384 KB — report, never raise", full.0, rest.0);
    assert!(cycled.0 <= full.0 + 64, "100 more copies {} KB anon vs {}: more than 64 KB kept", cycled.0, full.0);
    assert!(
        full.0 >= rest.0 + 100,
        "full history {} KB anon vs rest {}: fewer than 100 KB, the copies were not stored (measured +164…+196)",
        full.0,
        rest.0
    );
    assert!(cleared.0 + 64 <= full.0, "cleared {} KB anon vs full {}: the clear freed less than 64 KB", cleared.0, full.0);
}

/// Clipboard history: the launcher on a full history, open and closed. Two warm-up cycles first:
/// the first open's code and font pages, and a one-off ±130 KB step of the heap's state that the
/// first cycle leaves either way (readings after cycle 1 were 1,708 and 1,840 KB at the same
/// steady state of ≈ 1,730 KB; cycles 3 to 6 moved +16 KB in all). Four more cycles are measured.
#[test]
#[ignore = "headless sway, wtype and wl-clipboard (nix develop)"]
fn clipboard_launcher_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let (sway, d) = clipboard_mem_daemon("clip-open");
    clip_copies(&sway, 0, 50);
    std::thread::sleep(Duration::from_secs(1));
    clip_cycle(&sway, &d, 1);
    clip_cycle(&sway, &d, 2);
    let closed = (d.anonymous_kb(), d.pss_kb());
    let mut open_pss = 0;
    for n in 3..=6 {
        open_pss = clip_cycle(&sway, &d, n);
    }
    let again = (d.anonymous_kb(), d.pss_kb());
    eprintln!(
        "clipboard launcher anonymous (KB): warmed closed {}, closed again {} ({:+}) after 4 cycles; PSS: closed {}, open on 50 entries {open_pss}, again {}",
        closed.0,
        again.0,
        again.0 as i64 - closed.0 as i64,
        closed.1,
        again.1
    );
    // The rows are really there: Enter on the first reads back the newest copy (the 50th).
    assert_eq!(launcher(&sway, &Request::Clipboard), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 7, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Return"]).success());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    assert_eq!(common::wl_paste(&sway).as_deref(), Some(clip_text(49).as_str()), "the 50 entries are not in the box: {:?}", d.log());
    assert!(again.0 <= closed.0 + 128, "closed again {} KB anon vs {} KB before: more than 128 KB kept over 4 cycles", again.0, closed.0);
}

/// Clipboard history: after copies and after a `--clipboard` cycle the loop sleeps: a read timer
/// left armed (its deadline is inside the window) shows at once. Each window starts past SCTK's
/// key repeat (the cycle is closed by a typed Escape, then 1.6 s).
#[test]
#[ignore = "headless sway, wtype and wl-clipboard (nix develop)"]
fn at_rest_no_wakeups_after_copies() {
    require_release(cfg!(debug_assertions));
    let (sway, d) = clipboard_mem_daemon("clip-rest");
    std::thread::sleep(Duration::from_secs(2));
    const REST: Duration = Duration::from_secs(5);
    // Before the copies, over their whole span (5 × ≈ 0.3 s) and the rest window: the minute tick
    // never lands inside it, and a stray one-second read timer always does.
    away_from_the_minute(REST + Duration::from_secs(4));
    clip_copies(&sway, 0, 5);
    std::thread::sleep(Duration::from_millis(300));
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after copies");
    let after_copies = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after copies (5 s): {after_copies}");
    assert_eq!(after_copies, 0, "{after_copies} loop-thread wake-ups in 5 s after copies: {:?}", d.log());

    assert_eq!(launcher(&sway, &Request::Clipboard), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 1, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(1600));
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after a clipboard cycle");
    let after_cycle = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after a clipboard cycle (5 s): {after_cycle}");
    assert_eq!(after_cycle, 0, "{after_cycle} loop-thread wake-ups in 5 s after a clipboard cycle: {:?}", d.log());
}
