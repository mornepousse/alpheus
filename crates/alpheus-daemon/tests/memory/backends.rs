use super::*;

/// The bar on `outputs` headless outputs reading this sway itself (`mango` false: $SWAYSOCK) or a
/// FakeMango in its runtime directory; the system bus `bus`, pw-dump silent.
fn start_reading(name: &str, outputs: u32, bus: &PrivateBus, bar_toml: Option<&str>, mango: bool) -> (Sway, Option<FakeMango>, Daemon) {
    let sway = Sway::start(name, outputs);
    let fake = mango.then(|| FakeMango::start(&sway.runtime));
    let backend = match &fake {
        Some(m) => Backend::Mango(&m.socket),
        None => Backend::Sway,
    };
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml, system_bus: Some(&bus.address), pw_dump: PwDump::Silent, backend, ..DaemonOptions::default() },
    );
    assert!(d.wait_for(&format!("bar placed on HEADLESS-{outputs}"), DELAY), "{:?}", d.log());
    (sway, fake, d)
}

/// Startup PSS, every module, 3 outputs, under each backend — the fake
/// Hyprland (the reference, as `startup_pss_per_source`), Sway (this headless sway read through
/// its i3 IPC), Mango (a fake socket serving the real captures). Printed for the rows of docs/measurements.md.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn startup_pss_per_backend() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("per-backend");
    let _workstation = Workstation::serve(&bus);
    let mut report = Vec::new();
    {
        let (_sway, _hypr, d) = start("per-backend-hyprland", 3, &bus, None, Some(EVERYTHING), PwDump::Silent);
        std::thread::sleep(Duration::from_secs(3));
        report.push(("Hyprland (fake)", d.pss_kb(), d.threads()));
    }
    for (what, line, mango) in [("Sway", "compositor: Sway", false), ("Mango (fake socket)", "compositor: Mango", true)] {
        let (_sway, fake, d) =
            start_reading(&format!("per-backend-{}", if mango { "mango" } else { "sway" }), 3, &bus, Some(EVERYTHING), mango);
        assert!(d.wait_for(line, DELAY), "{:?}", d.log());
        if let Some(fake) = &fake {
            // The figure is the daemon reading the fake.
            wait_until_read(fake, &d);
        }
        std::thread::sleep(Duration::from_secs(3)); // as in startup_pss_per_source
        report.push((what, d.pss_kb(), d.threads()));
        assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
    }
    eprintln!("startup PSS (KB) and threads per backend: {report:?}");
    let (_, hyprland_kb, hyprland_threads) = report[0];
    for (what, kb, threads) in &report {
        assert!(*kb < STARTUP_MAX_KB, "{what}: {kb} KB >= 15 MB — report it with these figures, never raise: {report:?}");
        // Measured back to back: a backend costs at most 512 KB over the fake Hyprland's source.
        assert!(*kb <= hyprland_kb + 512, "{what}: {kb} KB > {hyprland_kb} + 512 KB (the fake Hyprland): {report:?}");
        // No new thread: the backend runs on the existing `compositor` thread.
        assert_eq!(*threads, hyprland_threads, "{what}: threads differ from the fake Hyprland's: {report:?}");
    }
}

/// At rest under Sway and under Mango, the compositor thread never wakes
/// (both block without a timeout), the daemon as at rest under the fake Hyprland.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_under_sway_and_mango() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("rest-backends");
    let _workstation = Workstation::serve(&bus);
    for (what, mango) in [("Sway", false), ("Mango", true)] {
        let (_sway, fake, d) = start_reading(&format!("rest-{}", what.to_lowercase()), 3, &bus, Some(AT_REST), mango);
        assert!(d.wait_for(&format!("compositor: {what}"), DELAY), "{:?}", d.log());
        if let Some(fake) = &fake {
            // At rest means reading the fake: both watches open before the window.
            wait_until_read(fake, &d);
        }
        std::thread::sleep(Duration::from_secs(2)); // end of startup
        let before = d.wakeups();
        let compositor_before = d.thread_wakeups("compositor").expect("the compositor thread runs");
        let ticks = d.cpu_ticks();
        std::thread::sleep(Duration::from_secs(5));
        assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), what);
        let delta = d.wakeups().saturating_sub(before);
        let compositor = d.thread_wakeups("compositor").unwrap().saturating_sub(compositor_before);
        eprintln!("wake-ups at rest under {what} (5 s): {delta} in all, compositor thread {compositor}");
        assert_eq!(compositor, 0, "the {what} source wakes at rest");
        assert!(delta <= 4, "{delta} wake-ups in 5 s at rest under {what}");
        assert!(d.log().iter().all(|l| !l.contains("source down")), "every source up: {:?}", d.log());
    }
}

/// The keyboard module's bars under Mango: without it (the baseline) and with it.
const NO_KEYBOARD_BAR: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
const KEYBOARD_BAR: &str = "modules = [\"workspaces\", \"window\", \"keyboard\", \"clock\"]\n";

/// The keyboard module under the fake Mango: PSS without it, with it, and after 100 then 200 layout
/// changes (two snapshots that differ only by the layout and the mode, alternated). Printed for
/// docs/measurements.md; the anonymous memory bounds the module (two short strings), the first 100
/// changes (the new letters' first rasterisation and the allocator's settling: flat from there on,
/// measured up to 500) and the next 100 (nothing kept per change: a slow leak cannot hide in the
/// first figure).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn keyboard_module_pss_under_mango() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kb-pss");
    let _workstation = Workstation::serve(&bus);
    let mut figures = Vec::new();
    for (name, bar) in [("kb-off", NO_KEYBOARD_BAR), ("kb-on", KEYBOARD_BAR)] {
        let (_sway, fake, d) = start_reading(name, 1, &bus, Some(bar), true);
        let fake = fake.expect("the fake Mango");
        wait_until_read(&fake, &d);
        std::thread::sleep(Duration::from_secs(3)); // as in startup_pss_per_source
        figures.push((d.pss_kb(), d.anonymous_kb()));
        if bar == KEYBOARD_BAR {
            for _ in 0..2 {
                for i in 0..100 {
                    fake.push_monitors(if i % 2 == 0 { "mango-monitors-layout-fr-only.json" } else { "mango-all-monitors.json" });
                    std::thread::sleep(Duration::from_millis(20));
                }
                std::thread::sleep(Duration::from_secs(2)); // the last change drawn
                figures.push((d.pss_kb(), d.anonymous_kb()));
            }
            assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
        }
    }
    report_keyboard_figures("Mango", &figures);
}

/// Prints and bounds the figures of a `keyboard_module_pss_under_*` run: (PSS, anonymous) KB off,
/// on, after 100 and after 200 layout changes.
fn report_keyboard_figures(what: &str, figures: &[(u64, u64)]) {
    let [(off, off_anon), (on, on_anon), (half, half_anon), (after, after_anon)] = figures[..] else { panic!("four figures: {figures:?}") };
    eprintln!(
        "keyboard module under {what}, PSS (anonymous) KB: off {off} ({off_anon}), on {on} ({on_anon}), after 100 layout changes {half} ({half_anon}), after 200 {after} ({after_anon})"
    );
    assert!(on_anon <= off_anon + 64, "the module costs {} KB anonymous", on_anon.saturating_sub(off_anon));
    assert!(half_anon <= on_anon + 64, "100 layout changes kept {} KB anonymous", half_anon.saturating_sub(on_anon));
    assert!(after_anon <= half_anon + 8, "the next 100 layout changes kept {} KB anonymous", after_anon.saturating_sub(half_anon));
}

/// The bar under the isolated Sway read as the compositor, with its two-layout virtual keyboard
/// there before the daemon (the session's GET_INPUTS names it); the system bus `bus`, pw-dump
/// silent. Returned once the compositor is read.
fn start_sway_keyboard(name: &str, bus: &PrivateBus, bar_toml: &str) -> (Sway, VirtualKeyboard, Daemon) {
    let sway = Sway::start(name, 1);
    let keyboard = sway.keyboard();
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(bar_toml),
            system_bus: Some(&bus.address),
            pw_dump: PwDump::Silent,
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("compositor: Sway", DELAY), "{:?}", d.log());
    (sway, keyboard, d)
}

/// The keyboard module under Sway: PSS without it, with it (the `input` and `mode` events and one
/// GET_INPUTS), and after 100 then 200 layout switches by the harness (`xkb_switch_layout next` on
/// its private socket: English (US), French, alternated). Printed for docs/measurements.md, bounded
/// as under Mango.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn keyboard_module_pss_under_sway() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kb-pss-sway");
    let _workstation = Workstation::serve(&bus);
    let mut figures = Vec::new();
    for (name, bar) in [("kb-sway-off", NO_KEYBOARD_BAR), ("kb-sway-on", KEYBOARD_BAR)] {
        let (sway, _keyboard, d) = start_sway_keyboard(name, &bus, bar);
        std::thread::sleep(Duration::from_secs(3)); // as in startup_pss_per_source
        figures.push((d.pss_kb(), d.anonymous_kb()));
        if bar == KEYBOARD_BAR {
            for _ in 0..2 {
                for _ in 0..100 {
                    sway.command("input type:keyboard xkb_switch_layout next");
                    std::thread::sleep(Duration::from_millis(20));
                }
                std::thread::sleep(Duration::from_secs(2)); // the last switch drawn
                figures.push((d.pss_kb(), d.anonymous_kb()));
            }
            assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
        }
    }
    report_keyboard_figures("Sway", &figures);
}

/// With the keyboard module, under Mango and under Sway, once a layout change is drawn the daemon
/// sleeps: no wake-up of the loop nor of the compositor thread in a 5 s window (no timer, no
/// polling).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_the_keyboard_module() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("kb-rest");
    let _workstation = Workstation::serve(&bus);
    // No clock: its minute tick is a planned wake-up of its own.
    let bar = "modules = [\"workspaces\", \"window\", \"keyboard\"]\n";
    for what in ["Mango", "Sway"] {
        // Kept to the end of the window: the fake Mango, or the Sway and its keyboard.
        let (_sway, _fake, _keyboard, d) = if what == "Mango" {
            let (sway, fake, d) = start_reading("kb-rest", 1, &bus, Some(bar), true);
            let fake = fake.expect("the fake Mango");
            wait_until_read(&fake, &d);
            std::thread::sleep(Duration::from_secs(2)); // end of startup
            fake.push_monitors("mango-monitors-layout-fr-only.json");
            (sway, Some(fake), None, d)
        } else {
            let (sway, keyboard, d) = start_sway_keyboard("kb-rest-sway", &bus, bar);
            std::thread::sleep(Duration::from_secs(2)); // end of startup
            sway.command("input type:keyboard xkb_switch_layout next");
            (sway, None, Some(keyboard), d)
        };
        quiet_loop(&d); // the change drawn, its frame done
        let (main_before, compositor_before, ticks) =
            (d.main_thread_wakeups(), d.thread_wakeups("compositor").expect("the compositor thread runs"), d.cpu_ticks());
        std::thread::sleep(Duration::from_secs(5));
        assert_no_spin(d.cpu_ticks() - ticks, Duration::from_secs(5), "with the keyboard module");
        let main = d.main_thread_wakeups().saturating_sub(main_before);
        let compositor = d.thread_wakeups("compositor").unwrap().saturating_sub(compositor_before);
        eprintln!("wake-ups at rest with the keyboard module under {what} (5 s): loop {main}, compositor thread {compositor}");
        assert_eq!((main, compositor), (0, 0), "the keyboard module wakes the daemon at rest under {what}");
    }
}
