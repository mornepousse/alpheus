use super::*;

/// The inotify watch adds nothing at rest, even right after a reload. Read in
/// docs/measurements.md as "0 wake-ups at rest" with the watch in place.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_a_theme_reload() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("theme-rest");
    let toml = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let (sway, _hypr, d) = start("theme-rest", 1, &bus, None, Some(toml), PwDump::Silent);
    let config = sway.runtime.join("config/alpheus");
    write_atomically(&config, "theme.toml", "theme = \"gruvbox\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: gruvbox, dark", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));
    const REST: Duration = Duration::from_secs(10);
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "the daemon after a theme reload");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after a theme reload (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s at rest after a reload");
    assert!(delta <= 8, "{delta} wake-ups in 10 s at rest after a reload");
}

/// 50 reloads (two presets in turn, three bars repainted each time) leave no
/// growth behind. Printed for docs/measurements.md; budget 768 KB (a leak of 64 KB per reload makes 3.2 MB).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn theme_reloads_no_growth() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("theme-reloads");
    let toml = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let (sway, _hypr, d) = start("theme-reloads", 3, &bus, None, Some(toml), PwDump::Silent);
    let config = sway.runtime.join("config/alpheus");
    let reload = |n: usize| {
        let theme = if n.is_multiple_of(2) { "tokyo-night" } else { "gruvbox" };
        write_atomically(&config, "theme.toml", &format!("theme = \"{theme}\"\nmode = \"dark\"\n"));
        assert!(d.wait_for_count("theme reloaded:", n + 1, DELAY), "reload {n}: {:?}", d.log());
    };
    reload(0);
    reload(1); // warm-up: both presets painted once
    std::thread::sleep(Duration::from_secs(2));
    reload(2);
    reload(3); // and once more: the first run after a build still settled by +444 KB
    std::thread::sleep(Duration::from_secs(2));
    let baseline = d.pss_kb();
    for n in 4..54 {
        reload(n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.pss_kb();
    eprintln!("theme reloads: PSS {baseline} KB after 4 warm-up reloads, {end} KB after 50 more (3 outputs)");
    assert!(end <= baseline + 768, "growth: {baseline} -> {end} KB over 50 reloads");
}

/// Every style, in the Theme tab's order (`flat` first), straight from the crate's list.
fn styles() -> Vec<&'static str> {
    alpheus_common::theme::settings::BarStyle::ALL.into_iter().map(|s| s.name()).collect()
}

/// `styles()` with `flat` last: the daemon starts on `flat`, so writing it first would reload nothing.
fn styles_flat_last() -> Vec<&'static str> {
    let mut all = styles();
    all.rotate_left(1);
    all
}

/// No style adds a wake-up at rest, `floating`'s reconfigured surfaces included.
/// Three outputs, 5 s per style, away from the minute so the clock never ticks inside a window.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_under_each_style() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("style-rest");
    let toml = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let (sway, _hypr, d) = start("style-rest", 3, &bus, None, Some(toml), PwDump::Silent);
    let config = sway.runtime.join("config/alpheus");
    const REST: Duration = Duration::from_secs(5);
    let mut report = Vec::new();
    for style in styles_flat_last() {
        write_atomically(&config, "theme.toml", &format!("theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"{style}\"\n"));
        assert!(d.wait_for(&format!(", style {style}"), DELAY), "{style}: {:?}", d.log());
        std::thread::sleep(Duration::from_secs(1)); // the repaint and, for floating, the configures settled
        away_from_the_minute(REST);
        let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
        std::thread::sleep(REST);
        assert_no_spin(d.cpu_ticks() - ticks, REST, style);
        let delta = d.wakeups().saturating_sub(before);
        let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
        report.push((style, delta, main_delta));
    }
    eprintln!("wake-ups at rest per style (5 s each, 3 outputs; style, whole daemon, loop thread): {report:?}");
    for (style, delta, main_delta) in &report {
        assert_eq!(*main_delta, 0, "{style}: loop-thread wake-ups at rest: {report:?}");
        assert!(*delta <= 4, "{style}: {delta} wake-ups in 5 s at rest: {report:?}");
    }
}

/// `start`, with `theme.toml` written before the daemon starts: the style is in effect from the
/// first paint, as on a real login.
fn start_styled(name: &str, outputs: u32, bus: &PrivateBus, bar_toml: &str, theme_toml: &str) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, outputs);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), theme_toml).unwrap();
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(bar_toml), system_bus: Some(&bus.address), pw_dump: PwDump::Silent, ..DaemonOptions::default() },
    );
    assert!(d.wait_for(&format!("bar placed on HEADLESS-{outputs}"), DELAY), "{:?}", d.log());
    (sway, hypr, d)
}

/// PSS at start under each style, every module, 3 outputs. A style costs its
/// branch, its corner masks (created on first use, a few hundred bytes) and, for floating, a
/// buffer 4 px taller and 12 px narrower: each within 512 KB of flat, all under the firm budget.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn startup_pss_per_style() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("per-style");
    let _workstation = Workstation::serve(&bus);
    let modules = "modules = [\"launcher\", \"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", \
                   \"resources\", \"clock\"]\n";
    let mut report = Vec::new();
    for (i, style) in styles().into_iter().enumerate() {
        let theme = format!("theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"{style}\"\n");
        let (_sway, _hypr, d) = start_styled(&format!("per-style-{i}"), 3, &bus, modules, &theme);
        std::thread::sleep(Duration::from_secs(3)); // as in startup_pss_per_source
        report.push((style, d.pss_kb()));
    }
    eprintln!("startup PSS per style (KB, all modules, 3 outputs): {report:?}");
    let flat = report[0].1;
    for (style, kb) in &report {
        assert!(*kb < STARTUP_MAX_KB, "{style}: {kb} KB >= 15 MB — report it, never raise: {report:?}");
        assert!(*kb <= flat + 512, "{style}: {kb} KB vs flat {flat} KB: {report:?}");
    }
}

/// 69 style switches after two warm-up laps (every one of the 23 styles three times; floating
/// reconfigures every bar, the masks are cached) leave no growth behind. Budget 768 KB, as for theme reloads.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn style_switches_no_growth() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("style-switches");
    let toml = "modules = [\"workspaces\", \"window\", \"clock\"]\n";
    let (sway, _hypr, d) = start("style-switches", 3, &bus, None, Some(toml), PwDump::Silent);
    let config = sway.runtime.join("config/alpheus");
    let switch = |n: usize| {
        let styles = styles_flat_last();
        let style = styles[n % styles.len()];
        write_atomically(&config, "theme.toml", &format!("theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"{style}\"\nopacity = 0.6\n"));
        assert!(d.wait_for_count("theme reloaded:", n + 1, DELAY), "switch {n} ({style}): {:?}", d.log());
        std::thread::sleep(Duration::from_millis(100)); // floating's configures land before the next write
    };
    for n in 0..46 {
        switch(n); // warm-up: every style painted twice, every mask created
    }
    std::thread::sleep(Duration::from_secs(2));
    let baseline = d.pss_kb();
    for n in 46..115 {
        switch(n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.pss_kb();
    eprintln!("style switches: PSS {baseline} KB after 46 warm-up switches, {end} KB after 69 more (3 outputs)");
    assert!(end <= baseline + 768, "growth: {baseline} -> {end} KB over 69 style switches");
}

/// The media module on the bar's own session link (tray off): its connection, Mpris, nothing else.
const MEDIA_BAR: &str = "modules = [\"workspaces\", \"window\", \"media\", \"clock\"]\n";
const NO_MEDIA_BAR: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";

/// `names` as fake players on `session`, each read by the daemon (its GetAll answered).
fn fake_players(session: &PrivateBus, names: &[&str]) -> Vec<FakePlayer> {
    let players: Vec<FakePlayer> = names.iter().map(|n| FakePlayer::start(session, PlayerSpec::playing(n, "Paper Lanterns"))).collect();
    for p in &players {
        assert!(p.wait_call("GetAll", DELAY).is_some(), "the daemon never read a fake player");
    }
    players
}

/// Bar step 5: what the media module costs at start with no player, and what 3 players add. Each
/// configuration alone, its daemon gone before the next. In mode `auto` (no `theme.toml`) the bar's
/// session link is open anyway, for the light/dark portal: the module adds its match rules and
/// Mpris to it. In mode `dark` nothing else opens it: the module's cost includes the connection
/// itself.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn media_module_pss_without_and_with_players() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("media-cost");
    let measure = |name: &str, toml: &str, players: &[&str], theme: Option<&str>| {
        let session = PrivateBus::start(&format!("{name}-session"));
        let sway = Sway::start(name, 1);
        if let Some(theme) = theme {
            let config = sway.runtime.join("config/alpheus");
            std::fs::create_dir_all(&config).unwrap();
            std::fs::write(config.join("theme.toml"), theme).unwrap();
        }
        let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
        let d = start_daemon_with(
            &sway,
            &DaemonOptions {
                bar_toml: Some(toml),
                system_bus: Some(&bus.address),
                session_bus: Some(&session.address),
                pw_dump: PwDump::Silent,
                ..DaemonOptions::default()
            },
        );
        assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
        // A cost of 0 must come from a module that runs, not from one that never started.
        if toml.contains("\"media\"") {
            assert!(d.wait_for("media: on the bar's session bus", DELAY), "{:?}", d.log());
        }
        let _players = fake_players(&session, players);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let base = measure("media-cost-a", NO_MEDIA_BAR, &[], None);
    let empty = measure("media-cost-b", MEDIA_BAR, &[], None);
    let three = measure("media-cost-c", MEDIA_BAR, &["alpha", "beta", "gamma"], None);
    let (module_cost, players_cost) = (empty.saturating_sub(base), three.saturating_sub(empty));
    const DARK: &str = "theme = \"catppuccin\"\nmode = \"dark\"\n";
    let dark_base = measure("media-cost-d", NO_MEDIA_BAR, &[], Some(DARK));
    let dark_empty = measure("media-cost-e", MEDIA_BAR, &[], Some(DARK));
    let own_link = dark_empty.saturating_sub(dark_base);
    eprintln!(
        "media PSS (KB): mode auto (the portal's link open anyway): {base} without the module, {empty} with it and no player \
         (module cost {module_cost}), {three} with 3 fake players (players cost {players_cost}); mode dark (no link otherwise): \
         {dark_base} without, {dark_empty} with it and no player (module and its own connection {own_link})"
    );
    assert!(three < STARTUP_MAX_KB, "{three} KB >= 15 MB — report it, never raise");
    assert!(module_cost <= 1024, "the module on the portal's connection costs {module_cost} KB (its rules and Mpris: ≤ 1 MB)");
    assert!(own_link <= 1024, "the module with its own connection costs {own_link} KB (≤ 1 MB)");
    assert!(players_cost <= 512, "3 players cost {players_cost} KB (bounded strings: ≤ 512 KB)");
}

/// Bar step 5: 100 track changes (each a new title, drawn) leave no growth behind. The titles
/// cycle through the glyphs the warm-up already drew: fresh glyphs on every title would only
/// measure the bounded glyph cache filling up (`painter::MAX_CACHE`, 2,048 glyphs; its bound is
/// `pss_under_budget_and_stable`'s), not the media path.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn track_changes_no_growth() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("media-tracks");
    let session = PrivateBus::start("media-tracks-session");
    let (_sway, _hypr, d) = start("media-tracks", 1, &bus, Some(&session), Some(MEDIA_BAR), PwDump::Silent);
    let players = fake_players(&session, &["lumen"]);
    let change = |n: i64| {
        players[0].set_track(
            &format!("Track {n} — 日本語 {}", varied_glyphs(n as u64 % 10)),
            "The Quiet Hours",
            200_000_000 + n * 1_000_000,
        );
        std::thread::sleep(Duration::from_millis(30));
    };
    for n in 0..10 {
        change(n); // warm-up
    }
    std::thread::sleep(Duration::from_secs(2));
    let baseline = d.pss_kb();
    for n in 10..110 {
        change(n);
    }
    std::thread::sleep(Duration::from_secs(2));
    let end = d.pss_kb();
    eprintln!("media track changes: PSS {baseline} KB after 10 warm-up changes, {end} KB after 100 more");
    assert!(end <= baseline + 512, "growth: {baseline} -> {end} KB over 100 track changes");
}

/// Bar step 5: a player playing, the popup closed — nothing ticks, on either host of the module.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_a_playing_player() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("media-rest");
    for (tray, toml) in [("off", MEDIA_BAR), ("on", "modules = [\"workspaces\", \"window\", \"media\", \"tray\", \"clock\"]\n")] {
        let session = PrivateBus::start(&format!("media-rest-{tray}-session"));
        let (_sway, _hypr, d) = start(&format!("media-rest-{tray}"), 1, &bus, Some(&session), Some(toml), PwDump::Silent);
        let _players = fake_players(&session, &["lumen"]);
        std::thread::sleep(TRAY_SETTLE);
        const REST: Duration = Duration::from_secs(10);
        away_from_the_minute(REST);
        let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
        std::thread::sleep(REST);
        assert_no_spin(d.cpu_ticks() - ticks, REST, "the daemon with a playing player");
        let delta = d.wakeups().saturating_sub(before);
        let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
        eprintln!("wake-ups at rest with a playing player (10 s, tray {tray}): {delta} whole daemon, {main_delta} loop thread");
        assert_eq!(main_delta, 0, "tray {tray}: {main_delta} loop-thread wake-ups in 10 s with a player playing, popup closed");
        assert!(delta <= 8, "tray {tray}: {delta} wake-ups in 10 s");
    }
}

const NO_NOTIFY_BAR: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";

fn close_notification(peer: &Peer, id: u32) {
    let m = dbus::Message::new_method_call(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "CloseNotification",
    )
    .unwrap()
    .append1(id);
    peer.call(m).unwrap();
}

/// Waits for one more "bubbles shown: {n}" line than there were before `act`: the fifty already
/// logged every count from 1 to 4, so a bare `wait_for` would match an old line.
fn shown_after(d: &Daemon, n: usize, act: impl FnOnce()) {
    let line = format!("bubbles shown: {n}");
    let before = d.count(&line);
    act();
    assert!(d.wait_for_count(&line, before + 1, DELAY), "{:?}", d.log());
}

/// 50 notifications from 10 apps, each expiring after 2 s: the history full at 50 once every
/// bubble went (the surface dropped).
fn fifty_into_the_history(d: &Daemon, client: &Peer) {
    for n in 0..50u32 {
        notify(client, &format!("App {}", n % 10), &format!("Event {n}: a fictional line of text"), 1, 2_000);
    }
    assert!(d.wait_for_count("bubbles surface dropped (empty)", 1, Duration::from_secs(60)), "{:?}", d.log());
}

/// The module serving with nothing, a 50-entry history, 4 bubbles shown,
/// then closed. The module off is measured on a daemon of its own; the rest in sequence on one.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn notifications_pss_idle_history_and_bubbles() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("notify-cost");
    let base = {
        let session = PrivateBus::start("notify-cost-a-session");
        let (_sway, _hypr, d) = start("notify-cost-a", 1, &bus, Some(&session), Some(NO_NOTIFY_BAR), PwDump::Silent);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let session = PrivateBus::start("notify-cost-b-session");
    let (_sway, _hypr, d) = start("notify-cost-b", 1, &bus, Some(&session), Some(NOTIFY_BAR), PwDump::Silent);
    wait_for_the_notification_server(&session);
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    let client = Peer::connect(&session);
    fifty_into_the_history(&d, &client);
    std::thread::sleep(TRAY_SETTLE);
    let history = d.pss_kb();
    let mut critical = Vec::new();
    shown_after(&d, 4, || critical.extend((0..4).map(|n| notify(&client, "Monitor", &format!("Alert {n}"), 2, -1))));
    std::thread::sleep(TRAY_SETTLE);
    let shown = d.pss_kb();
    for id in critical {
        close_notification(&client, id);
    }
    assert!(d.wait_for_count("bubbles surface dropped (empty)", 2, DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let closed = d.pss_kb();
    let (module_cost, history_cost, bubbles_cost) =
        (idle.saturating_sub(base), history.saturating_sub(idle), shown.saturating_sub(history));
    eprintln!(
        "notifications PSS (KB): {base} without the module, {idle} serving with nothing (module cost {module_cost}), \
         {history} with 50 entries (history cost {history_cost}), {shown} with 4 bubbles (bubbles cost {bubbles_cost}), {closed} once closed"
    );
    assert!(shown < STARTUP_MAX_KB, "{shown} KB >= 15 MB — report it, never raise");
    assert!(module_cost <= 1024, "the server and the bell cost {module_cost} KB (≤ 1 MB)");
    assert!(history_cost <= 512, "50 entries cost {history_cost} KB (capped strings: ≤ 512 KB; ≈ 125 KB at worst)");
    assert!(bubbles_cost <= 2048, "4 bubbles cost {bubbles_cost} KB (their own pool, two buffers: ≤ 2 MB)");
    assert!(closed <= history + 256, "closed: {closed} KB vs {history} KB before them — the surface and its pool must go");
}

/// At rest with a sticky critical bubble shown over a 50-entry history, then
/// with every bubble gone — no timer, no wake-up, no spin.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_with_notifications() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("notify-rest");
    let session = PrivateBus::start("notify-rest-session");
    let (_sway, _hypr, d) = start("notify-rest", 1, &bus, Some(&session), Some(NOTIFY_BAR), PwDump::Silent);
    wait_for_the_notification_server(&session);
    let client = Peer::connect(&session);
    fifty_into_the_history(&d, &client);
    let mut sticky = 0;
    shown_after(&d, 1, || sticky = notify(&client, "Monitor", "Disk almost full", 2, -1));
    for what in ["a sticky bubble shown", "every bubble gone"] {
        if what == "every bubble gone" {
            close_notification(&client, sticky);
            assert!(d.wait_for_count("bubbles surface dropped (empty)", 2, DELAY), "{:?}", d.log());
        }
        std::thread::sleep(TRAY_SETTLE);
        const REST: Duration = Duration::from_secs(10);
        away_from_the_minute(REST);
        let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
        std::thread::sleep(REST);
        assert_no_spin(d.cpu_ticks() - ticks, REST, what);
        let delta = d.wakeups().saturating_sub(before);
        let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
        eprintln!("wake-ups at rest with notifications (10 s, {what}): {delta} whole daemon, {main_delta} loop thread");
        assert_eq!(main_delta, 0, "{what}: {main_delta} loop-thread wake-ups in 10 s");
        assert!(delta <= 8, "{what}: {delta} wake-ups in 10 s");
    }
}

/// The OSD's bars: the volume module (the sound source either way), with and without the OSD. A
/// 5 s timeout, so the pill is still up when its PSS is read.
const OSD_BAR: &str = "modules = [\"workspaces\", \"window\", \"volume\", \"osd\", \"clock\"]\n[osd]\ntimeout_ms = 5000\n";
const NO_OSD_BAR: &str = "modules = [\"workspaces\", \"window\", \"volume\", \"clock\"]\n";

/// The module on with nothing shown (its cost over the same bar without it), one
/// pill shown, then gone. The module off runs on a daemon of its own; the rest in sequence on one.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_pss_idle_shown_and_gone() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("osd-cost");
    let base = {
        let (_sway, _hypr, d) = start("osd-cost-a", 1, &bus, None, Some(NO_OSD_BAR), PwDump::Fifo);
        std::thread::sleep(TRAY_SETTLE);
        d.pss_kb()
    };
    let (sway, _hypr, d) = start("osd-cost-b", 1, &bus, None, Some(OSD_BAR), PwDump::Fifo);
    assert!(d.wait_for("osd: sound baseline", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let idle = d.pss_kb();
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface on", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1)); // configured and painted; up until 5 s
    let shown = d.pss_kb();
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    let gone = d.pss_kb();
    let (module_cost, pill_cost) = (idle.saturating_sub(base), shown.saturating_sub(idle));
    eprintln!(
        "osd PSS (KB): {base} without the module, {idle} with it at rest (module cost {module_cost}), \
         {shown} with the pill shown (pill cost {pill_cost}), {gone} once gone"
    );
    assert!(shown < STARTUP_MAX_KB, "{shown} KB >= 15 MB — report it, never raise");
    assert!(module_cost <= 256, "the OSD at rest costs {module_cost} KB (a sound state and three instants: ≤ 256 KB)");
    assert!(pill_cost <= 1024, "one pill costs {pill_cost} KB (its own pool, two buffers of one row: ≤ 1 MB)");
    assert!(gone <= idle + 256, "gone: {gone} KB vs {idle} KB before it — the surface and its pool must go");
}

/// Once a pill went, no timer, no wake-up, no spin; a passive pill too (a Bluetooth flip on the fake
/// BlueZ, the build under test knowing `[osd] kinds`).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_the_osd() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("osd-rest");
    let bluez = FakeBluez::serve(&bus);
    // A base from before the kinds would refuse the key: it runs the plain bar.
    let passive = std::env::var_os("ALPHEUS_DEMON_UNDER_TEST").is_none();
    let toml = if passive { format!("{OSD_BAR}kinds = [\"volume\", \"mic\", \"bluetooth\"]\n") } else { OSD_BAR.to_string() };
    let (sway, _hypr, d) = start("osd-rest", 1, &bus, None, Some(&toml), PwDump::Fifo);
    assert!(d.wait_for("osd: sound baseline", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(1300)); // the start-up grace
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    if passive {
        bluez.set_powered(false);
        assert!(d.wait_for("bluetooth off", DELAY), "{:?}", d.log());
        assert!(d.wait_for_count("osd surface dropped (timeout", 2, DELAY), "{:?}", d.log());
    }
    std::thread::sleep(TRAY_SETTLE);
    const REST: Duration = Duration::from_secs(10);
    away_from_the_minute(REST);
    let (before, main_before, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the pill");
    let delta = d.wakeups().saturating_sub(before);
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("wake-ups at rest after the osd (10 s): {delta} whole daemon, {main_delta} loop thread");
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 10 s");
    assert!(delta <= 8, "{delta} wake-ups in 10 s");
}
