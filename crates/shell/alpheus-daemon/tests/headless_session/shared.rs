//! Helpers shared by the modules of this suite.

use super::*;
use std::fmt::Write as _;

/// An executable `<runtime>/bin/<name>` with `body` (after the shebang); returns its path.
pub(crate) fn tools_script(sway: &Sway, name: &str, body: &str) -> PathBuf {
    let bin = sway.runtime.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let path = bin.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}
/// `--tools` once more, the `n`th box of the test shown, then wtype's `args` (its own 300 ms start).
pub(crate) fn tools_open_and_type(sway: &Sway, d: &Daemon, n: usize, args: &[&str]) {
    assert_eq!(launcher(sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, n, DELAY), "{:?}", d.log());
    let mut all = vec!["-s", "300"];
    all.extend_from_slice(args);
    assert!(wtype(sway, &all).success());
}
/// A folder of the wallpaper tests' fixtures (`wallpaper::SPLIT`, `GREEN`, `BAD`), the three of them in this
/// order, and the launcher.toml of a `[wallpaper]` on it: `color` and no `then` (`extra` adds keys).
pub(crate) fn wallpaper_setup(sway: &Sway, extra: &str) -> String {
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    std::fs::write(walls.join(wallpaper::SPLIT), wallpaper::split_png()).unwrap();
    std::fs::write(walls.join(wallpaper::GREEN), wallpaper::green_jpeg()).unwrap();
    std::fs::write(walls.join(wallpaper::BAD), b"not an image\n").unwrap();
    format!("[wallpaper]\ndir = \"{}\"\ncolor = \"{}\"\n{extra}", walls.display(), wallpaper::COLOR)
}
/// A bar with the tray first (its first icon at cell 1, x ≈ 12 px) and the clock last (right end),
/// on a private session bus; one KDE-like fake item.
pub(crate) fn tray_bar(name: &str, extra: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon, FakeItem) {
    let bus = PrivateBus::start(name);
    let (sway, hypr) = compositor(name, 1);
    let toml = format!("modules = [\"tray\", \"clock\"]\n{extra}");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let item = FakeItem::start(&bus, Spec::kde(1));
    // Registered, its eight Gets answered, the bar redrawn: well under a second on the private bus.
    thread::sleep(Duration::from_secs(1));
    (bus, sway, hypr, d, item)
}
/// A KDE-like fake whose menu is FakeMenu::sample(): "Open" (selected at open), "Mute", "Low",
/// "High", a separator, "Disabled", a hidden entry, "More" (two children, fetched on demand).
pub(crate) fn menu_bar(name: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon, FakeItem) {
    let bus = PrivateBus::start(name);
    let (sway, hypr) = compositor(name, 1);
    let toml = "modules = [\"tray\", \"clock\"]\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(toml), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let mut spec = Spec::kde(1);
    spec.menu = Some(FakeMenu::sample());
    let item = FakeItem::start(&bus, spec);
    thread::sleep(Duration::from_secs(1)); // registered, read, drawn
    (bus, sway, hypr, d, item)
}
/// Keys typed after wtype's keyboard appeared (the bar's surface takes it).
pub(crate) fn keys(sway: &Sway, names: &[&str]) {
    let mut args = vec!["-s", "300"];
    for n in names {
        args.extend(["-k", n]);
    }
    assert!(wtype(sway, &args).success());
}
/// A bar with only the clock (cells 1 to ~16 of HEADLESS-1, from x ≈ 8 px), and `extra` bar.toml lines.
pub(crate) fn clock_bar(name: &str, extra: &str) -> (Sway, FakeHyprland, Daemon) {
    let (sway, hypr) = compositor(name, 1);
    let toml = format!("modules = [\"clock\"]\n{extra}");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300)); // configured and drawn
    (sway, hypr, d)
}
/// The bar still runs a second later, and never panicked: a debug build's panic takes a while to
/// print its backtrace before the abort, so the log is checked too.
pub(crate) fn survives(d: &mut Daemon, after: &str) {
    assert_eq!(d.exit(Duration::from_millis(1000)), None, "the bar died after {after}: {:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("panicked")), "the bar panicked after {after}: {:?}", d.log());
}
/// The bar alone with its clock: its left edge is plain background.
pub(crate) const CLOCK_BAR: &str = "modules = [\"clock\"]\n";
/// A pixel of the bar's plain background on HEADLESS-1, far from the clock.
pub(crate) const BAR_BACKGROUND: (u32, u32) = (2, 2);
/// The clock of a bar with only that module is centred (`[clock] center`) on the 1280 px output.
pub(crate) const CLOCK_AT: (u32, u32) = (640, 10);
pub(crate) fn rgb(c: Rgb) -> [u8; 3] {
    [c.0, c.1, c.2]
}
pub(crate) fn bar_bg(theme: &str) -> [u8; 3] {
    rgb(preset(theme).unwrap().dark.bar_bg)
}
pub(crate) fn popup_bg(theme: &str) -> [u8; 3] {
    rgb(preset(theme).unwrap().dark.popup_bg)
}
/// A column of pixels, top to bottom.
pub(crate) fn column(s: &Ppm, x: u32) -> Vec<[u8; 3]> {
    (0..s.height).filter_map(|y| s.at(x, y)).collect()
}
/// A bar on catppuccin dark, painted (its background checked), its config directory returned.
pub(crate) fn theme_bar(name: &str) -> (Sway, FakeHyprland, Daemon, PathBuf) {
    let (sway, hypr) = compositor(name, 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), ..DaemonOptions::default() });
    assert!(d.wait_for("theme: catppuccin, dark", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let (x, y) = BAR_BACKGROUND;
    let mocha = bar_bg("catppuccin");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(mocha)), "never on Mantle: {:?}", d.log());
    (sway, hypr, d, config)
}
/// The bar's middle row (22 px high by default).
pub(crate) const MIDDLE: u32 = 11;
/// Polls `ok` for 10 s at most.
pub(crate) fn wait_until(ok: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}
/// A bar on catppuccin dark holding the launcher's button and the clock: a block at the left edge
/// (which the split shapes need) and the centred clock. Also returns
/// what the compositor draws where the bar's right end will be, read BEFORE the bar exists: what a
/// transparent pixel there must show (grim drops alpha, and there is no swaybg in these tests).
pub(crate) fn shape_bar(name: &str) -> (Sway, FakeHyprland, Daemon, PathBuf, [u8; 3]) {
    let sway = Sway::start(name, 1);
    let t = Instant::now();
    let behind = loop {
        if let Some(p) = sway.screenshot("HEADLESS-1").and_then(|s| s.at(s.width - 20, MIDDLE)) {
            break p;
        }
        assert!(t.elapsed() < DELAY, "grim never read the empty output");
        thread::sleep(Duration::from_millis(50));
    };
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    let modules = "modules = [\"launcher\", \"clock\"]\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(modules), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let mocha = bar_bg("catppuccin");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(s.width - 20, MIDDLE) == Some(mocha)), "calm, end to end: {:?}", d.log());
    assert_ne!(behind, mocha, "the checks bite only if the compositor's background differs from bar_bg");
    (sway, hypr, d, config, behind)
}
/// A wallpaper colour file of the 16 roles whose `bar_bg` is `bg`.
pub(crate) fn wallpaper(bg: &str) -> String {
    let roles = [
        ("pill_bg", "#203040"),
        ("popup_bg", "#203040"),
        ("raised", "#344454"),
        ("selection", "#485868"),
        ("fg", "#e0e0e0"),
        ("fg_dim", "#808080"),
        ("on_accent", "#102030"),
        ("accent", "#ffaa00"),
        ("accent_container", "#ffaa00"),
        ("accent2", "#55ff55"),
        ("accent2_container", "#55ff55"),
        ("ok", "#55ff55"),
        ("warn", "#ffb000"),
        ("error", "#ff5555"),
        ("urgent", "#ff5555"),
    ];
    let mut text = format!("bar_bg = \"{bg}\"\n");
    for (name, colour) in roles {
        let _ = writeln!(text, "{name} = \"{colour}\"");
    }
    text
}
/// How many connections `pid` holds on `bus`, as the bus driver sees them (each unique name's process).
pub(crate) fn connections_of(bus: &PrivateBus, pid: u32) -> usize {
    let peer = Peer::connect(bus);
    let call = |member: &str| {
        dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", member).unwrap()
    };
    let names: Vec<String> = peer.call(call("ListNames")).unwrap().read1().unwrap();
    names
        .iter()
        .filter(|n| n.starts_with(':'))
        .filter(|n| {
            // `String::as_str`, not `RefArg::as_str` (in scope here), which gives an Option.
            let m = call("GetConnectionUnixProcessID").append1(String::as_str(n));
            peer.call(m).ok().and_then(|r| r.read1::<u32>().ok()) == Some(pid)
        })
        .count()
}
/// The media module at the left of the bar (`modules`), on a private session bus, with one fake
/// player playing "Harbor Lights" (fictional) started before the daemon; `theme` written to
/// theme.toml when given.
pub(crate) fn media_daemon(name: &str, modules: &str, theme: Option<&str>) -> (PrivateBus, Sway, FakeHyprland, Daemon, FakePlayer) {
    let (bus, sway, hypr, d, player, ()) = media_daemon_with(name, modules, theme, |_| ());
    (bus, sway, hypr, d, player)
}
/// `media_daemon`, with `before` run on the bus once the player is up and before the daemon starts
/// (a peer the daemon must find there, like the portal); its result is handed back last.
pub(crate) fn media_daemon_with<T>(
    name: &str,
    modules: &str,
    theme: Option<&str>,
    before: impl FnOnce(&PrivateBus) -> T,
) -> (PrivateBus, Sway, FakeHyprland, Daemon, FakePlayer, T) {
    let bus = PrivateBus::start(name);
    let player = FakePlayer::start(&bus, PlayerSpec::playing("tidewave", "Harbor Lights"));
    let extra = before(&bus);
    let (sway, hypr) = compositor(name, 1);
    if let Some(text) = theme {
        let config = sway.runtime.join("config/alpheus");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("theme.toml"), text).unwrap();
    }
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(modules), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    (bus, sway, hypr, d, player, extra)
}
/// The pixels of the media module at the bar's left edge ("▶ Harbor Lights", cells 2 to 17 at
/// ≈ 8.4 px).
pub(crate) fn media_cells(s: &Ppm) -> Vec<[u8; 3]> {
    (2..20).flat_map(|y| (16..150).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect()
}
/// The pixels of the media popup's title row (row 0, its 30 content cells), hung from MEDIA_AT.
pub(crate) fn popup_title(s: &Ppm) -> Vec<[u8; 3]> {
    let ((x0, y), (x1, _)) = (popup_cell(0, 1, 0), popup_cell(0, 30, 0));
    (y - 8..y + 8).flat_map(|y| (x0 - 4..x1 + 4).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect()
}
/// Waits until the media popup is on screen: its title row drawn in the accent (catppuccin dark).
/// "media popup shown" is logged when the popup is asked for, before the compositor's configure
/// and the first buffer that maps it; a click in that gap lands on no surface, and sway ends the
/// grab ("popup closed (dismissed)"). A click meant for the popup waits for this.
pub(crate) fn wait_for_the_popup_drawn(sway: &Sway, d: &Daemon) {
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| popup_title(s).contains(&accent)), "the popup drawn: {:?}", d.log());
}
/// Layout coordinates of the popup's cell (column, row) on a bar whose media zone starts at cell 2 at
/// x = `bar_x`: the popup hangs from that cell (≈ 17 px: the margin, then the block's pad), under the
/// 22 px bar, its frame ≈ 4 px at the
/// sides and ≈ 7 px at the top, ≈ 8.4 px cells, 22 px rows. The middle of the cell: a few px of
/// error in these estimates still lands in it (a button takes 5 cells, a row 22 px).
pub(crate) fn popup_cell(bar_x: u32, column: u32, row: u32) -> (u32, u32) {
    (bar_x + 17 + 4 + (column * 84 + 42) / 10, 22 + 7 + row * 22 + 11)
}
/// Waits until the minute's turn (the clock's redraw, one per bar) is neither about to come nor
/// just past: seconds 2 to 50.
pub(crate) fn away_from_the_minute() {
    away_from_the_minute_until(50);
}
/// Waits for a second from 2 to `latest`. Seconds 0 and 1 are refused too: the clock redraws at the
/// turn, and a slow runner handles that redraw after a test that stopped waiting at second 0 has
/// taken its count.
pub(crate) fn away_from_the_minute_until(latest: u8) {
    while !(2..=latest).contains(&alpheus_base::sys::clock::LocalTime::now().0.second) {
        thread::sleep(Duration::from_millis(200));
    }
}
/// The loop thread's wake-ups and CPU ticks over 5 s, away from the minute's turn (the clock is the
/// bar's only other timer).
pub(crate) fn activity_over_5_s(d: &Daemon) -> (u64, u64) {
    away_from_the_minute();
    thread::sleep(Duration::from_millis(300));
    let (before, ticks) = (d.main_thread_wakeups(), d.main_thread_cpu_ticks());
    thread::sleep(Duration::from_secs(5));
    (d.main_thread_wakeups().saturating_sub(before), d.main_thread_cpu_ticks().saturating_sub(ticks))
}
/// The loop thread's wake-ups over 5 s while something ticks.
pub(crate) fn wakeups_over_5_s(d: &Daemon) -> u64 {
    activity_over_5_s(d).0
}
/// The loop thread's wake-ups over 5 s at rest, its CPU checked too: a busy spin makes no wake-up.
pub(crate) fn rest_over_5_s(d: &Daemon) -> u64 {
    let (wakeups, ticks) = activity_over_5_s(d);
    assert_no_spin(ticks, Duration::from_secs(5), "the loop thread");
    wakeups
}
/// Fails with `why` (and the log) when the loop woke or spun over the next 5 s, away from the minute's turn.
pub(crate) fn assert_at_rest(d: &Daemon, why: &str) {
    let wakeups = rest_over_5_s(d);
    assert_eq!(wakeups, 0, "the loop woke {wakeups} times: {why}: {:?}", d.log());
}
/// The loop's wake-ups while `player` broadcasts five Seeked over 1.5 s: none once the popup closed,
/// since the bar's Seeked match rule goes with it (the bus then delivers it nothing).
pub(crate) fn wakeups_over_seeked(d: &Daemon, player: &FakePlayer) -> u64 {
    away_from_the_minute();
    let (before, ticks) = (d.main_thread_wakeups(), d.main_thread_cpu_ticks());
    for us in 1..=5 {
        player.seeked(us * 1_000_000);
        thread::sleep(Duration::from_millis(300));
    }
    assert_no_spin(d.main_thread_cpu_ticks().saturating_sub(ticks), Duration::from_millis(1500), "the loop thread");
    d.main_thread_wakeups().saturating_sub(before)
}
pub(crate) const BELL_BAR: &str = "modules = [\"notifications\", \"clock\"]\n";
/// Inside the bell on a bar whose first module is `notifications` (cell 2, ≈ 8.4 px a cell): the
/// status block starts at the left edge when there is no workspace or window module, as the tray's
/// icon at (21, 10) does in the tray tests.
pub(crate) const BELL_AT: (u32, u32) = (21, 10);
/// The bell alone on the bar (or `modules`), on a private session bus; `before` runs on the bus
/// before the daemon starts (a mako already holding the name).
pub(crate) fn bell_daemon<T>(
    name: &str,
    modules: &str,
    before: impl FnOnce(&PrivateBus) -> T,
) -> (PrivateBus, Sway, FakeHyprland, Daemon, T) {
    let bus = PrivateBus::start(name);
    let extra = before(&bus);
    let (sway, hypr, d) =
        boot(name, 1, &DaemonOptions { bar_toml: Some(modules), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    (bus, sway, hypr, d, extra)
}
pub(crate) fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}
/// Waits (10 s at most) until `org.freedesktop.Notifications` has an owner on `bus`: the daemon serves.
pub(crate) fn wait_for_the_server(bus: &PrivateBus) {
    let peer = Peer::connect(bus);
    let t = Instant::now();
    loop {
        let m = dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner")
            .unwrap()
            .append1("org.freedesktop.Notifications");
        if peer.call(m).unwrap().read1::<bool>().unwrap() {
            return;
        }
        assert!(t.elapsed() < DELAY, "the daemon never took org.freedesktop.Notifications");
        thread::sleep(Duration::from_millis(20));
    }
}
/// Do-not-disturb on before the daemon starts: the empty file `$XDG_STATE_HOME/alpheus/dnd` (the
/// harness points `XDG_STATE_HOME` at `<runtime>/state`).
pub(crate) fn dnd_on_before_start(sway: &Sway) {
    write_dnd_file(sway, "");
}
/// The same with `text` in the file (`until <unix>\n`, `sharing\n`).
pub(crate) fn write_dnd_file(sway: &Sway, text: &str) {
    let dir = sway.runtime.join("state/alpheus");
    std::fs::create_dir_all(&dir).unwrap();
    for d in [sway.runtime.join("state"), dir.clone()] {
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    std::fs::write(dir.join("dnd"), text).unwrap();
}
/// The OSD's tests' bar: the volume (its sound source), the OSD, the clock. `extra`: more `[osd]`
/// lines.
pub(crate) fn osd_bar(sway: &Sway, extra: &str) -> String {
    format!(
        "modules = [\"workspaces\", \"volume\", \"osd\", \"clock\"]\n[osd]\nbacklight_dir = \"{}\"\n{extra}",
        sway.runtime.join("backlight").display()
    )
}
/// After the baseline, past the start-up grace (1 s).
pub(crate) const GRACE_OVER: Duration = Duration::from_millis(1300);
/// A daemon on `outputs` headless outputs (the fixture's focus on HEADLESS-2 when there are two),
/// catppuccin dark, the `Fifo` fake pw-dump. Returned once the OSD took its sound baseline and the
/// grace is over. `before`: what the test puts in place first (a fake backlight).
pub(crate) fn osd_daemon(name: &str, outputs: u32, extra: &str, before: impl FnOnce(&Sway)) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, outputs);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    before(&sway);
    let toml = osd_bar(&sway, extra);
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), pw_dump: PwDump::Fifo, ..DaemonOptions::default() });
    assert!(d.wait_for(&format!("bar placed on HEADLESS-{outputs}"), DELAY), "{:?}", d.log());
    assert!(d.wait_for("osd: sound baseline", DELAY), "{:?}", d.log());
    thread::sleep(GRACE_OVER);
    (sway, hypr, d)
}
/// The pill on `s` in the colour `bg`: its gap to the bottom edge (px below its last background
/// row, down the output's centre column) and its leftmost and rightmost background pixels 3 px
/// above that row (inside its bottom inset, where no glyph is). None: no pill on that column.
pub(crate) fn osd_box_in(s: &Ppm, bg: [u8; 3]) -> Option<(u32, u32, u32)> {
    let cx = s.width / 2;
    let bottom = (0..s.height).rev().find(|&y| s.at(cx, y) == Some(bg))?;
    let y = bottom.checked_sub(3)?;
    let (mut left, mut right) = (cx, cx);
    while left > 0 && s.at(left - 1, y) == Some(bg) {
        left -= 1;
    }
    while s.at(right + 1, y) == Some(bg) {
        right += 1;
    }
    Some((s.height - 1 - bottom, left, right))
}
pub(crate) fn osd_box(s: &Ppm) -> Option<(u32, u32, u32)> {
    osd_box_in(s, popup_bg("catppuccin"))
}
/// A fake backlight device under the test's runtime directory (`osd_bar`'s `backlight_dir`), as
/// sysfs shows it: a number and a newline in each file.
pub(crate) fn fake_backlight(sway: &Sway, name: &str, brightness: u32, max: u32) -> PathBuf {
    let dir = sway.runtime.join("backlight").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("brightness"), format!("{brightness}\n")).unwrap();
    std::fs::write(dir.join("max_brightness"), format!("{max}\n")).unwrap();
    dir
}
pub(crate) fn osd_brightness(sway: &Sway) -> i32 {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = [OsString::from("--osd"), OsString::from(OsdVerb::Brightness.word())];
    run(&args, &socket_path(&sway.runtime), &mut std::io::empty(), &mut out, &mut err)
}
/// Waits for the pill's surface line that ends with `what` (`osd::describe`'s words), whatever the
/// output it is on. The line is written when the surface appears, not for a change it then shows.
pub(crate) fn osd_shown(d: &Daemon, what: &str) -> bool {
    let end = format!(": {what}");
    wait_until(|| d.log().iter().any(|l| l.contains("osd surface on ") && l.ends_with(&end)))
}
pub(crate) const QUICK_BAR: &str = "modules = [\"volume\", \"quick\", \"clock\"]\n";
/// A press on the volume module: the first one, from cell 2.
pub(crate) const VOLUME_AT: (u32, u32) = (24, 10);
/// The quick panel's bar (catppuccin dark): the volume and the panel, a private system bus with no
/// power-profiles-daemon (the D-Bus source settles instead of retrying), the `Fifo` fake pw-dump,
/// fake `wpctl`, `brightnessctl`, `rfkill` and `alpheus` recording their calls, a fake
/// backlight.
pub(crate) fn quick_daemon(name: &str, extra: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon) {
    quick_daemon_on(name, QUICK_BAR, extra)
}
/// `quick_daemon` with its own `modules` line.
pub(crate) fn quick_daemon_on(name: &str, modules: &str, extra: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon) {
    quick_daemon_on_outputs(name, 1, modules, extra)
}
/// `quick_daemon_on` on `outputs` screens (the fake Hyprland's focused output is HEADLESS-2).
pub(crate) fn quick_daemon_on_outputs(name: &str, outputs: u32, modules: &str, extra: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon) {
    let bus = PrivateBus::start(name);
    let sway = Sway::start(name, outputs);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    for program in ["wpctl", "brightnessctl", "rfkill", "alpheus"] {
        fake_recorder(&sway, program);
    }
    fake_backlight(&sway, "intel_backlight", 9696, 19393);
    let toml = format!("{modules}[osd]\nbacklight_dir = \"{}\"\n{extra}", sway.runtime.join("backlight").display());
    let options =
        DaemonOptions { bar_toml: Some(&toml), system_bus: Some(&bus.address), pw_dump: PwDump::Fifo, ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    for output in 2..=outputs {
        assert!(d.wait_for(&format!("bar placed on HEADLESS-{output}"), DELAY), "{:?}", d.log());
    }
    thread::sleep(Duration::from_millis(500)); // pw-dump's initial state read, the bar drawn
    (bus, sway, hypr, d)
}
/// Waits until `program` recorded `call`.
pub(crate) fn wait_for_call(sway: &Sway, program: &str, call: &str) -> bool {
    wait_until(|| recorded(sway, program).iter().any(|c| c == call))
}
/// The panel's lines below the bar (the first six, its whole width), hanging from cell 1.
pub(crate) fn quick_panel(s: &Ppm) -> Vec<[u8; 3]> {
    let ((x0, y0), (x1, y1)) = (popup_cell(0, 0, 0), popup_cell(0, u32::from(alpheus_quick::panel::quick::WIDTH) + 1, 5));
    (y0 - 11..y1 + 11).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect()
}
/// The loop thread's wake-ups in the second after `batch` reaches the fake pw-dump.
pub(crate) fn wakeups_over_a_batch(sway: &Sway, d: &Daemon, batch: &str) -> u64 {
    away_from_the_minute();
    thread::sleep(Duration::from_millis(300));
    let before = d.main_thread_wakeups();
    pw_dump_send(&sway.runtime, batch);
    thread::sleep(Duration::from_secs(1));
    d.main_thread_wakeups().saturating_sub(before)
}
pub(crate) fn quick_verb(sway: &Sway, args: &[&str]) -> i32 {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    run(&args, &socket_path(&sway.runtime), &mut std::io::empty(), &mut out, &mut err)
}
/// Twice the daemon's TOGGLE_DEBOUNCE (250 ms, crate-private): a verb that really toggles.
pub(crate) const PAST_DEBOUNCE: Duration = Duration::from_millis(500);
/// The network module and the panel; `More…` a fake; the backlight directory one with no device
/// (never the real /sys).
pub(crate) fn wifi_bar(sway: &Sway) -> String {
    format!(
        "modules = [\"network\", \"quick\", \"clock\"]\n[quick]\nwifi_more = [\"fake-more\"]\n[osd]\nbacklight_dir = \"{}\"\n",
        sway.runtime.join("no-backlight").display()
    )
}
/// The quick panel's Wi-Fi (catppuccin dark): the network module and the panel; a private system bus
/// with the fake NetworkManager (fictional: Maison-Test 80 % saved, Bureau-Test 60 % WPA2, Cafe-Libre
/// 40 % open; nothing connected); a fake `nmcli` recording its argv and its standard input; the
/// `Fifo` fake pw-dump.
pub(crate) fn wifi_daemon(name: &str) -> (PrivateBus, FakeNetworkManager, Sway, FakeHyprland, Daemon) {
    let bus = PrivateBus::start(name);
    let aps = vec![FakeAp::new("Maison-Test", 80, true), FakeAp::new("Bureau-Test", 60, true), FakeAp::new("Cafe-Libre", 40, false)];
    let nm = FakeNetworkManager::serve(&bus, aps, vec![(UUID_HOME.into(), "Maison-Test".into())]);
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    fake_stdin_recorder(&sway, "nmcli");
    fake_recorder(&sway, "fake-more");
    let toml = wifi_bar(&sway);
    let options =
        DaemonOptions { bar_toml: Some(&toml), system_bus: Some(&bus.address), pw_dump: PwDump::Fifo, ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500)); // the network module drawn
    (bus, nm, sway, hypr, d)
}
/// Waits until the fake NetworkManager answered the detail's reads: its own evidence is the access
/// points' reads (only the Wi-Fi detail makes them) and a saved profile's settings (the last of the
/// detail's reads); the VPN row reads the same profiles with the same calls, so
/// then the calls must stop coming for 300 ms, which also lets the state reach the panel and be painted.
/// The VPN reading ends on the actives the network domain reads too, so there is no call of its own
/// to wait for: calls that never stop for DELAY (a reader re-reading in a loop) are a failure.
pub(crate) fn wait_for_the_detail(nm: &FakeNetworkManager) -> bool {
    let has = |prefix: &str| nm.calls().iter().any(|c| c.starts_with(prefix));
    let read = wait_until(|| has("GetAll /org/freedesktop/NetworkManager/AccessPoint/") && has("GetSettings "));
    let start = Instant::now();
    let mut seen = nm.calls().len();
    while start.elapsed() < DELAY {
        thread::sleep(Duration::from_millis(300));
        let now = nm.calls().len();
        if now == seen {
            return read;
        }
        seen = now;
    }
    false
}
/// Waits until the fake NetworkManager was asked for the saved profile `n` (from 1).
pub(crate) fn wait_for_the_profile(nm: &FakeNetworkManager, n: usize) -> bool {
    let call = format!("GetSettings /org/freedesktop/NetworkManager/Settings/{n}");
    let read = wait_until(|| nm.calls().contains(&call));
    thread::sleep(Duration::from_millis(300));
    read
}
/// Any pixel of the panel's first lines in catppuccin dark's warn: the `failed` tag.
pub(crate) fn warn_in_the_panel(s: &Ppm) -> bool {
    let warn = rgb(preset("catppuccin").unwrap().dark.warn);
    quick_panel(s).contains(&warn)
}
/// Closes the panel with Escape (out of the detail, then the rows).
pub(crate) fn close_the_panel(sway: &Sway, d: &Daemon) {
    keys(sway, &["Escape", "Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
}
/// The fake BlueZ's paired headset, `CasqueBT` (support/bluez.rs: device 2).
pub(crate) const CASQUE: u8 = 2;
/// No device name, address or object path of the fixtures in the daemon's log (BlueZ
/// paths embed the address).
pub(crate) fn no_device_logged(d: &Daemon) -> bool {
    !d.log()
        .iter()
        .any(|l| ["CasqueBT", "Keyboard-Test", "Speaker-X", "AA:BB", "AA_BB", "/org/bluez/hci0/dev"].iter().any(|s| l.contains(s)))
}
/// Pixels of the bar's text band — rows 4 to 17, columns [x0, x1) — that differ from the bar's own
/// background (its pixel at (x1, 1), above any text).
pub(crate) fn ink(shot: &Ppm, x0: u32, x1: u32) -> usize {
    let Some(background) = shot.at(x1, 1) else { return 0 };
    (4..18).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| shot.at(x, y).is_some_and(|p| p != background)).count()
}
/// A bar under the fake Mango on catppuccin dark with `module_colors = "none"`, `modules` its
/// `modules = […]` line; returned once both watches are connected and the bar is placed.
pub(crate) fn mango_keyboard_daemon(name: &str, modules: &str) -> (Sway, FakeMango, Daemon) {
    let sway = Sway::start(name, 1);
    let mango = FakeMango::start(&sway.runtime);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"none\"\n").unwrap();
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(modules), backend: Backend::Mango(&mango.socket), ..DaemonOptions::default() },
    );
    assert!(d.wait_for("compositor: Mango ($MANGO_INSTANCE_SIGNATURE)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(wait_until(|| mango.requests() == ["watch all-clients", "watch all-monitors"]), "{:?}", mango.requests());
    (sway, mango, d)
}
/// Waits until the loop's wake-up count holds still for 300 ms (the first snapshots drawn; 5 s at
/// most) and returns it.
pub(crate) fn quiet_loop(d: &Daemon) -> u64 {
    let t = Instant::now();
    let mut last = d.main_thread_wakeups();
    loop {
        thread::sleep(Duration::from_millis(300));
        let now = d.main_thread_wakeups();
        if now == last {
            return now;
        }
        assert!(t.elapsed() < DELAY, "the loop never settled: {:?}", d.log());
        last = now;
    }
}
/// The bar's height in px (default font): the glyphs are looked for above it.
pub(crate) const BAR_HEIGHT: u32 = 22;
/// `privacy_daemon` with `extra` appended to bar.toml (a `[privacy]` section pointing at fake
/// roots) and `quiet` the hues that must be absent from the bar once it is up.
pub(crate) fn privacy_daemon_with(name: &str, modules: &str, extra: &str, quiet: &[[u8; 3]]) -> (Sway, FakeHyprland, Daemon) {
    privacy_daemon_before(name, modules, extra, quiet, |_| ())
}
/// `privacy_daemon_with`, `before` running once sway is up and before the daemon starts.
pub(crate) fn privacy_daemon_before(
    name: &str,
    modules: &str,
    extra: &str,
    quiet: &[[u8; 3]],
    before: impl FnOnce(&Sway),
) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, 1);
    before(&sway);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"none\"\n").unwrap();
    fake_recorder(&sway, "wpctl");
    let toml = format!("{modules}[resources]\nsensor = \"alpheus-it-no-sensor\"\n{extra}");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), pw_dump: PwDump::Fifo, ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500)); // pw-dump's initial state read, the bar drawn
    let shot = sway.screenshot("HEADLESS-1").expect("grim");
    for &hue in quiet {
        assert_eq!(on_the_bar(&shot, hue), None, "no glyph at rest, nothing else in {hue:?}: {:?}", d.log());
    }
    (sway, hypr, d)
}
/// The rest tests' bar: the default modules but the resources, which tick by design.
pub(crate) const PRIVACY_REST_BAR: &str = "modules = [\"workspaces\", \"window\", \"privacy\", \"volume\", \"clock\"]\n";
pub(crate) fn privacy_orange() -> [u8; 3] {
    rgb(preset("catppuccin").unwrap().dark.hues.orange)
}
pub(crate) fn privacy_green() -> [u8; 3] {
    rgb(preset("catppuccin").unwrap().dark.hues.green)
}
pub(crate) fn privacy_red() -> [u8; 3] {
    rgb(preset("catppuccin").unwrap().dark.hues.red)
}
/// Whether `p` is `colour` drawn over the bar's background at half coverage or more: on the line
/// from the background to `colour`, at least half way, within a few levels of it. The screen glyph
/// is thin outlines: anti-aliased, no pixel of it is fully covered at scale 1.
pub(crate) fn inked_in(p: [u8; 3], colour: [u8; 3]) -> bool {
    let bg = bar_bg("catppuccin").map(f64::from);
    let (p, c) = (p.map(f64::from), colour.map(f64::from));
    let (d, v): (Vec<f64>, Vec<f64>) = (0..3).map(|i| (c[i] - bg[i], p[i] - bg[i])).unzip();
    let t = (0..3).map(|i| d[i] * v[i]).sum::<f64>() / (0..3).map(|i| d[i] * d[i]).sum::<f64>();
    let off = (0..3).map(|i| (v[i] - t * d[i]).powi(2)).sum::<f64>().sqrt();
    t >= 0.5 && off <= 16.0
}
/// The leftmost and rightmost x of the pixels inked in `colour` on the bar. None: none there.
pub(crate) fn on_the_bar(s: &Ppm, colour: [u8; 3]) -> Option<(u32, u32)> {
    let xs: Vec<u32> = (0..BAR_HEIGHT)
        .flat_map(|y| (0..s.width).map(move |x| (x, y)))
        .filter(|&(x, y)| s.at(x, y).is_some_and(|p| inked_in(p, colour)))
        .map(|(x, _)| x)
        .collect();
    Some((*xs.iter().min()?, *xs.iter().max()?))
}
/// Waits until a glyph in `colour` is on the bar; returns the middle of its x span.
pub(crate) fn wait_for_the_glyph(sway: &Sway, d: &Daemon, colour: [u8; 3]) -> u32 {
    let at = Cell::new(None);
    let shown = sway.wait_for_screen("HEADLESS-1", |s| {
        at.set(on_the_bar(s, colour));
        at.get().is_some()
    });
    assert!(shown, "the glyph {colour:?} never drawn: {:?}", d.log());
    let (x0, x1) = at.get().unwrap();
    u32::midpoint(x0, x1)
}
/// Screenshots until no glyph in `colour` is on the bar (10 s at most); how long that took from
/// `since`, or None if it never went.
pub(crate) fn glyph_gone_after(sway: &Sway, colour: [u8; 3], since: Instant) -> Option<Duration> {
    while since.elapsed() < DELAY {
        if sway.screenshot("HEADLESS-1").is_some_and(|s| on_the_bar(&s, colour).is_none()) {
            return Some(since.elapsed());
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}
/// `wait_for_the_privacy_popup` for a heading in `orange`'s place: the camera's green. Its holder's
/// name, `fakecam`, is 7 cells as `firefox` is.
pub(crate) fn wait_for_the_privacy_popup_in(sway: &Sway, d: &Daemon, heading_hue: [u8; 3], name_width: std::ops::RangeInclusive<u32>) {
    let (orange, bg) = (heading_hue, popup_bg("catppuccin"));
    let drawn = |s: &Ppm| {
        let heading: Vec<(u32, u32)> = (BAR_HEIGHT + 2..s.height.min(120))
            .flat_map(|y| (0..s.width).map(move |x| (x, y)))
            .filter(|&(x, y)| s.at(x, y) == Some(orange))
            .collect();
        let (Some(left), Some(top), Some(bottom)) =
            (heading.iter().map(|p| p.0).min(), heading.iter().map(|p| p.1).min(), heading.iter().map(|p| p.1).max())
        else {
            return false;
        };
        // The name's row: 22 px under the heading's, on the popup's background.
        let middle = u32::midpoint(top, bottom) + 22;
        let ink: Vec<u32> = (middle - 8..middle + 8)
            .flat_map(|y| (left..left + 100).map(move |x| (x, y)))
            .filter(|&(x, y)| s.at(x, y).is_some_and(|c| c != bg))
            .map(|(x, _)| x)
            .collect();
        let (Some(from), Some(to)) = (ink.iter().min(), ink.iter().max()) else {
            return false;
        };
        // 4 cells in (≈ 34 px; the scan stops short of the narrowest popup's right frame, the camera's), 7 cells wide (≈ 59 px), a few px of glyph bearing either way.
        (24..=44).contains(&(from - left)) && name_width.contains(&(to - from))
    };
    assert!(sway.wait_for_screen("HEADLESS-1", drawn), "the popup with its holder drawn: {:?}", d.log());
}
/// Waits for `hook-rec` to have recorded `n` calls, then returns them.
pub(crate) fn hook_calls(sway: &Sway, d: &Daemon, n: usize) -> Vec<String> {
    assert!(
        wait_until(|| recorded(sway, "hook-rec").len() >= n),
        "{n} calls never recorded: {:?} {:?}",
        recorded(sway, "hook-rec"),
        d.log()
    );
    recorded(sway, "hook-rec")
}
/// Past the quiet window: an edge before it only moves a seed.
pub(crate) fn past_the_quiet_window() {
    thread::sleep(alpheus_daemon::features::hooks::QUIET + Duration::from_millis(500));
}
pub(crate) const TIMER_END_MODULES: &str = "[\"timer\", \"notifications\", \"clock\"]";
pub(crate) const NOTES_SHOWN: &str = "notes shown on";
pub(crate) const CLIP_ON: &str = "[clipboard]\nenabled = true\n";
pub(crate) fn clip_daemon(name: &str, bar_toml: Option<&str>) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, bar_toml, ..DaemonOptions::default() });
    ready(&d);
    (sway, d)
}
/// One copy by an app: it lasts as long as the child lives. Waits (bounded) until the selection
/// is this text, then a short settle lets the daemon read it.
pub(crate) fn clip_copy(sway: &Sway, text: &str, sensitive: bool) -> common::WlCopyChild {
    clip_copy_or_refused(sway, text, sensitive).expect("the copy helper exited before it served the text")
}
/// `clip_copy`, or None when `wl-copy` itself exits with a failure (an option it does not know).
pub(crate) fn clip_copy_or_refused(sway: &Sway, text: &str, sensitive: bool) -> Option<common::WlCopyChild> {
    let mut child = wl_copy(sway, text, None, sensitive);
    let start = Instant::now();
    while wl_paste(sway).as_deref() != Some(text) {
        if child.failed() {
            return None;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "the selection never became the copied text");
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(200));
    Some(child)
}
/// What a Shield test starts the daemon with.
pub(crate) struct ShieldSetup<'a> {
    /// The argument `on` passes to `fake-shield`: `on`, or `fail` for a refused password.
    pub(crate) on_arg: &'a str,
    /// How many of the fixture's blocked devices `fake-shield list` prints.
    pub(crate) devices: usize,
    /// The flag exists before the daemon starts.
    pub(crate) flag_present: bool,
    /// `[shield]` is written (false: no table at all).
    pub(crate) configured: bool,
    /// A private session bus: alpheus takes `org.freedesktop.Notifications` on it (notices are given).
    pub(crate) serving: bool,
    /// More of bar.toml (`[hooks]`).
    pub(crate) extra: &'a str,
    /// The `notifications` module is in `modules` (without a session bus its connection retries on a
    /// doubling backoff: a few wake-ups in the first seconds, nothing to do with Shield mode).
    pub(crate) notifications: bool,
    /// `fake-shield list` sleeps this many seconds before it prints.
    pub(crate) list_secs: u32,
    /// The flag's directory is a link to the config directory: the watch cannot tell them apart, so
    /// the flag is not watched (the degraded mode).
    pub(crate) degraded: bool,
}
pub(crate) struct ShieldWorld {
    pub(crate) sway: Sway,
    pub(crate) _hypr: FakeHyprland,
    pub(crate) d: Daemon,
    pub(crate) flag: PathBuf,
    pub(crate) record: PathBuf,
    pub(crate) _bus: Option<PrivateBus>,
    /// The system bus, serving nothing: the D-Bus source settles instead of retrying on a backoff.
    pub(crate) _system: PrivateBus,
}
/// The Shield bar (catppuccin dark): only `quick`, `notifications` and `shield`, an empty pw-dump graph
/// (no volume row), no NetworkManager, BlueZ or power profile, no backlight, no session command: the
/// Shield row is the panel's first (each test reads the rows from the `quick shown` line before pressing
/// a key, so a harness change fails loudly instead of acting on another row).
pub(crate) fn shield_daemon(name: &str, o: &ShieldSetup) -> ShieldWorld {
    let bus = o.serving.then(|| PrivateBus::start(name));
    let system = PrivateBus::start(&format!("{name}-system"));
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"none\"\n").unwrap();
    let flag = if o.degraded {
        let link = sway.runtime.join("shield-link");
        std::os::unix::fs::symlink(&config, &link).unwrap();
        link.join("flag")
    } else {
        sway.runtime.join("shield-state/flag")
    };
    let record = sway.runtime.join("shield-record");
    fake_env_recorder(&sway, "hook-rec");
    shield_stub(&sway, &flag, &record, o.devices, o.list_secs);
    if o.flag_present {
        std::fs::write(&flag, "").unwrap();
    }
    let table = if o.configured {
        format!(
            "[shield]\nflag = {:?}\non = [\"fake-shield\", {:?}]\noff = [\"fake-shield\", \"off\"]\nblocked = [\"fake-shield\", \"list\"]\nallow = [\"fake-shield\", \"allow\", \"{{id}}\"]\n",
            flag.display().to_string(),
            o.on_arg
        )
    } else {
        String::new()
    };
    let modules = if o.notifications { "[\"quick\", \"notifications\", \"shield\"]" } else { "[\"quick\", \"shield\"]" };
    let toml =
        format!("modules = {modules}\n[osd]\nbacklight_dir = \"{}\"\n{table}{}", sway.runtime.join("no-backlight").display(), o.extra);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(&toml),
            pw_dump: PwDump::Empty,
            system_bus: Some(&system.address),
            session_bus: bus.as_ref().map(|b| b.address.as_str()),
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    if let Some(b) = &bus {
        wait_for_the_server(b);
    }
    thread::sleep(Duration::from_millis(500)); // the first reading of the flag, the bar drawn
    ShieldWorld { sway, _hypr: hypr, d, flag, record, _bus: bus, _system: system }
}
/// A hash of the whole screen (two screens are told apart, never read).
pub(crate) fn fingerprint(s: &Ppm) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for y in 0..s.height {
        for x in 0..s.width {
            let p = s.at(x, y).map_or(0, |p| u64::from(p[0]) << 16 | u64::from(p[1]) << 8 | u64::from(p[2]));
            h = (h ^ p).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// The Power tab's `battery` verbs on a real daemon with no UPower: the reading is `off`, and a
/// button's ask is refused in words (the key is not `true`), nothing reaching a keeper.
#[test]
#[ignore = "headless sway (nix develop)"]
fn battery_verb_round_trip() {
    let sway = Sway::start("battery-verb", 1);
    let mut d = start_daemon(&sway);
    ready(&d);
    let Reply::Battery(body) = launcher(&sway, &Request::Battery) else { panic!("not a battery reply: {:?}", d.log()) };
    assert_eq!(body, "off\n");
    assert!(matches!(launcher(&sway, &Request::BatteryAsk(true)), Reply::Error(m) if m.contains("charge_limit is not true")));
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}
