//! The media module and its popup.

use super::*;

const MEDIA_LINK_BAR: &str = "modules = [\"media\", \"clock\"]\n";
const MEDIA_TRAY_BAR: &str = "modules = [\"media\", \"tray\", \"clock\"]\n";
const GET_ALL: &str = "org.freedesktop.DBus.Properties.GetAll(org.mpris.MediaPlayer2.Player)";
const IDENTITY: &str = "org.freedesktop.DBus.Properties.Get(org.mpris.MediaPlayer2, Identity)";

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn with_the_tray_the_media_module_adds_no_connection() {
    let (bus, _sway, _hypr, d, player) = media_daemon("media-on-tray", MEDIA_TRAY_BAR, None);
    assert!(d.wait_for("media: on the tray's session bus", DELAY), "{:?}", d.log());
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    assert_eq!(connections_of(&bus, d.pid()), 1, "the tray's connection carries it: {:?}", d.log());
    assert_eq!(player.calls(), [GET_ALL, IDENTITY]);
    assert_eq!(d.count("media: on the bar's session bus"), 0, "{:?}", d.log());
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn without_the_tray_in_mode_auto_one_connection_serves_the_portal_and_the_players() {
    // The portal is up before the daemon: its ReadOne is answered on the media module's link.
    let (bus, _sway, _hypr, d, player, portal) = media_daemon_with("media-auto", MEDIA_LINK_BAR, None, |bus| FakePortal::start(bus, 2));
    assert!(d.wait_for("media: on the bar's session bus", DELAY), "{:?}", d.log());
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    assert!(d.wait_for("appearance: the portal says light", DELAY), "the portal was followed on the same link: {:?}", d.log());
    assert_eq!(connections_of(&bus, d.pid()), 1, "never two: {:?}", d.log());
    assert_eq!(player.calls(), [GET_ALL, IDENTITY]);
    assert_eq!(portal.calls().len(), 1, "{:?}", portal.calls());
    assert_eq!(d.count("tray:"), 0, "the tray module is off: {:?}", d.log());
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn without_the_tray_in_a_fixed_mode_the_connection_is_for_the_players_alone() {
    let (bus, _sway, _hypr, d, _player) = media_daemon("media-dark", MEDIA_LINK_BAR, Some("mode = \"dark\"\n"));
    let portal = FakePortal::start(&bus, 2);
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(connections_of(&bus, d.pid()), 1, "{:?}", d.log());
    assert_eq!(portal.calls(), Vec::<String>::new(), "a fixed mode never asks");
    assert_eq!(d.count("appearance:"), 0, "{:?}", d.log());
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn switching_to_auto_joins_the_media_connection() {
    let (bus, sway, _hypr, d, _player) = media_daemon("media-join", MEDIA_LINK_BAR, Some("mode = \"dark\"\n"));
    let portal = FakePortal::start(&bus, 2);
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    write_atomically(&sway.runtime.join("config/alpheus"), "theme.toml", "mode = \"auto\"\n");
    assert!(d.wait_for("appearance: the portal says light", DELAY), "{:?}", d.log());
    assert_eq!(connections_of(&bus, d.pid()), 1, "joined, never a second connection: {:?}", d.log());
    assert_eq!(portal.calls().len(), 1);
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn without_the_media_module_nothing_touches_the_players() {
    let (bus, _sway, _hypr, d, player) = media_daemon("media-absent", "modules = [\"clock\"]\n", Some("mode = \"dark\"\n"));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(connections_of(&bus, d.pid()), 0, "no connection, so no rule and no call: {:?}", d.log());
    assert_eq!(player.calls(), Vec::<String>::new());
    assert_eq!(d.count("media:"), 0, "{:?}", d.log());
}

/// The private session bus dying — the media module goes away, nothing spins.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_dead_session_bus_takes_the_media_module_away_and_nothing_spins() {
    // `icons`: the purple play glyph is how this sees the module drawn; the mode stays auto.
    let (mut bus, sway, _hypr, mut d, player) = media_daemon("media-bus-dies", MEDIA_LINK_BAR, Some("module_colors = \"icons\"\n"));
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    // Playing: the module's play glyph takes the purple (catppuccin dark, mode auto without a
    // portal); paused, the whole module is muted.
    let purple = rgb(preset("catppuccin").unwrap().dark.hues.purple);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| media_cells(s).contains(&purple)), "never drawn playing: {:?}", d.log());
    // Playing to paused: the module stays, so no second "shown" line.
    player.set("PlaybackStatus", text("Paused"));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| !media_cells(s).contains(&purple)), "never repainted paused: {:?}", d.log());
    bus.kill();
    assert!(d.wait_for("media: the session bus closed", DELAY), "{:?}", d.log());
    assert!(d.wait_for("media: hidden", DELAY), "{:?}", d.log());
    // The dead socket stays readable: its source must be gone, or the loop spins.
    thread::sleep(Duration::from_millis(500));
    let (before, ticks) = (d.main_thread_wakeups(), d.main_thread_cpu_ticks());
    thread::sleep(Duration::from_millis(4500));
    let wakeups = d.main_thread_wakeups() - before;
    assert!(wakeups <= 4, "{wakeups} wake-ups of the loop in 4.5 s after the bus closed");
    assert_no_spin(d.main_thread_cpu_ticks() - ticks, Duration::from_millis(4500), "after the bus closed");
    assert_eq!(d.count("media: the session bus closed"), 1, "{:?}", d.log());
    assert_eq!((d.count("media: shown"), d.count("media: hidden")), (1, 1), "one line each way: {:?}", d.log());
    assert_eq!(d.count("media: on the bar's session bus"), 1, "never reconnected: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// Inside "▶ Harbor Lights" at the bar's left edge (cells 1 to 16, ≈ 8.4 px each): the title's
/// third cell.
const MEDIA_AT: (u32, u32) = (30, 10);

/// A middle click and one wheel notch each way on the media module reach the fake player: one
/// call per gesture, in order, and no popup.
fn clicks_reach_the_player(name: &str, modules: &str) {
    // `icons`: the purple play glyph is how this sees the module drawn.
    let (_bus, sway, _hypr, d, player) = media_daemon(name, modules, Some("mode = \"dark\"\nmodule_colors = \"icons\"\n"));
    assert!(d.wait_for("media: shown", DELAY), "{:?}", d.log());
    // Drawn: the play glyph in the purple (catppuccin dark), as in the bus-dies test.
    let purple = rgb(preset("catppuccin").unwrap().dark.hues.purple);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| media_cells(s).contains(&purple)), "never drawn: {:?}", d.log());
    let (x, y) = MEDIA_AT;
    sway.click(x, y, "button2");
    assert_eq!(player.wait_call("PlayPause", DELAY).as_deref(), Some("org.mpris.MediaPlayer2.Player.PlayPause()"), "{:?}", d.log());
    sway.scroll(x, y, "up", 1);
    assert_eq!(player.wait_call("Next", DELAY).as_deref(), Some("org.mpris.MediaPlayer2.Player.Next()"), "{:?}", d.log());
    sway.scroll(x, y, "down", 1);
    assert_eq!(player.wait_call("Previous", DELAY).as_deref(), Some("org.mpris.MediaPlayer2.Player.Previous()"), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    let controls: Vec<String> = player.calls().into_iter().filter(|c| c.starts_with("org.mpris.MediaPlayer2.Player.")).collect();
    assert_eq!(
        controls,
        ["org.mpris.MediaPlayer2.Player.PlayPause()", "org.mpris.MediaPlayer2.Player.Next()", "org.mpris.MediaPlayer2.Player.Previous()"],
        "one call per gesture"
    );
    assert_eq!(d.count("popup"), 0, "a middle click or the wheel opens nothing: {:?}", d.log());
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_middle_click_and_the_wheel_reach_the_player_on_the_bars_link() {
    clicks_reach_the_player("media-clicks-link", MEDIA_LINK_BAR);
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_middle_click_and_the_wheel_reach_the_player_through_the_tray() {
    clicks_reach_the_player("media-clicks-tray", MEDIA_TRAY_BAR);
}

/// The media bar on a private session bus on `outputs` outputs: the fake player "lumen" playing
/// "Paper Lanterns" by Marlowe Vane (fictional), plus one playing "Second Song" per name in `extra`; read and drawn.
fn media_bar(name: &str, outputs: u32, extra: &[&str]) -> (PrivateBus, Sway, FakeHyprland, Daemon, Vec<FakePlayer>) {
    let bus = PrivateBus::start(name);
    let (sway, hypr) = compositor(name, outputs);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    // `icons`: the purple play glyph is how these tests see the module drawn.
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"icons\"\n").unwrap();
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(MEDIA_LINK_BAR), session_bus: Some(&bus.address), ..DaemonOptions::default() },
    );
    assert!(d.wait_for(&format!("bar placed on HEADLESS-{outputs}"), DELAY), "{:?}", d.log());
    let mut players = vec![FakePlayer::start(&bus, PlayerSpec::playing("lumen", "Paper Lanterns"))];
    assert!(players[0].wait_call("GetAll", DELAY).is_some(), "the daemon read the fake player: {:?}", d.log());
    // Read and drawn: a player plays, so the module shows in the purple (catppuccin dark).
    let purple = rgb(preset("catppuccin").unwrap().dark.hues.purple);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| media_cells(s).contains(&purple)), "never drawn: {:?}", d.log());
    // Each extra player, the latest to play, takes the bar: on screen before the next one (or the
    // test) starts. Its GetAll asked is not its reply read: a test taking the bar as its reference
    // before that could see the previous player, and miss the change it waits for.
    for n in extra {
        let before = sway.screenshot("HEADLESS-1").map(|s| media_cells(&s)).unwrap();
        let player = FakePlayer::start(&bus, PlayerSpec::playing(n, "Second Song"));
        assert!(player.wait_call("GetAll", DELAY).is_some(), "the daemon read {n}: {:?}", d.log());
        assert!(sway.wait_for_screen("HEADLESS-1", |s| media_cells(s) != before), "{n} never took the bar: {:?}", d.log());
        players.push(player);
    }
    (bus, sway, hypr, d, players)
}

/// How many pixels of the popup's row `row` differ from its first pixel (the background): zero for a
/// row with nothing drawn.
fn popup_row_ink(s: &Ppm, row: u32) -> usize {
    let ((x0, y), (x1, _)) = (popup_cell(0, 1, row), popup_cell(0, 30, row));
    let px: Vec<[u8; 3]> = (y - 8..y + 8).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect();
    px.first().map_or(0, |bg| px.iter().filter(|p| *p != bg).count())
}

#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn the_media_popup_opens_on_a_left_click_and_escape_closes_it() {
    let (_bus, sway, _hypr, d, _players) = media_bar("media-open", 1, &[]);
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for("media popup shown", DELAY), "{:?}", d.log());
    // The fake track's title and artist, as the popup draws them (the log names neither): the title
    // row in the accent, the artist row drawn too.
    wait_for_the_popup_drawn(&sway, &d);
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    assert!(popup_row_ink(&shot, 1) > 0, "the artist row is drawn: {:?}", d.log());
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    // On sway the release waits for Escape's key-up on the bar's surface.
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "the keyboard stayed bound at rest: {:?}", d.log());
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for_count("media popup shown", 2, DELAY), "opens again: {:?}", d.log());
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for("popup closed (outside click)", DELAY), "a second click on the module closes it: {:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("media popup shown"), 2, "closed, not reopened by the same click: {:?}", d.log());
}

#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn the_popup_buttons_reach_the_player() {
    let (_bus, sway, _hypr, d, players) = media_bar("media-buttons", 1, &[]);
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for("media popup shown", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    // Rows: title, artist, time, buttons (row 3); ⏭ at content column 20, boxed column 21.
    let (x, y) = popup_cell(0, 21, 3);
    sway.click(x, y, "button1");
    assert!(players[0].wait_call("Next", DELAY).is_some(), "a click on ⏭: {:?} / {:?}", players[0].calls(), d.log());
    assert_eq!(d.count("popup closed"), 0, "a click inside the popup keeps it open: {:?}", d.log());
    keys(&sway, &["Left", "Return"]); // from ⏭ (the click selected it) to ⏯
    assert!(players[0].wait_call("PlayPause", DELAY).is_some(), "Enter on ⏯: {:?}", players[0].calls());
    assert!(
        players[0]
            .calls()
            .iter()
            .all(|c| !c.contains("Seek") && !c.contains("SetPosition") && !c.contains("Volume") && !c.contains("Raise")),
        "never seeks, sets volume or raises: {:?}",
        players[0].calls()
    );
}

/// The bar whose popup Escape closed goes with its output while Escape is still down (sway): the
/// release deferred on its surface goes then, not at a key-up or leave that can never come.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn a_bar_removed_while_escape_is_down_releases_the_keyboard() {
    let (_bus, sway, _hypr, d, _players) = media_bar("media-unplug-escape", 2, &[]);
    sway.command("output HEADLESS-1 pos 0 0");
    sway.command("output HEADLESS-2 pos 3000 0");
    thread::sleep(Duration::from_millis(500));
    sway.click(3000 + MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for("media popup shown", DELAY), "{:?}", d.log());
    // Escape pressed and held 4 s: one wtype, its virtual keyboard alive throughout.
    let held = wtype_spawn(&sway, &["-s", "300", "-P", "Escape", "-s", "4000", "-p", "Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(200));
    assert_eq!(d.count("keyboard released"), 0, "Escape is down: the release waits: {:?}", d.log());
    sway.command("output HEADLESS-2 disable");
    assert!(d.wait_for("bar removed from HEADLESS-2", DELAY), "{:?}", d.log());
    assert!(d.wait_for("keyboard released", Duration::from_secs(2)), "released with the bar, Escape still down: {:?}", d.log());
    held.wait().unwrap();
}

/// The 1 s tick: never with the popup closed (0 wake-ups at rest with a player playing), every
/// second while it is open and the player plays, gone again once the player pauses.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn the_tick_runs_only_while_the_popup_is_open_and_the_player_plays() {
    let (_bus, sway, _hypr, d, players) = media_bar("media-tick", 1, &[]);
    sway.hover(640, 400);
    assert_at_rest(&d, "at rest, popup closed, player playing");
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for("media popup shown", DELAY), "{:?}", d.log());
    let open = wakeups_over_5_s(&d);
    assert!((4..=12).contains(&open), "about one tick a second while open and playing: {open}");
    players[0].set_status("Paused");
    thread::sleep(Duration::from_secs(1));
    assert_at_rest(&d, "paused while open: the tick is disarmed");
    players[0].set_status("Playing");
    thread::sleep(Duration::from_secs(1));
    assert!(wakeups_over_5_s(&d) >= 4, "playing again: the tick is back");
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    sway.hover(640, 400);
    // SCTK arms its key repeat timer at the press of Escape and, at the release, only forgets the
    // key: the timer fires once at the repeat delay (600 ms on sway), finds no key and drops itself.
    thread::sleep(Duration::from_secs(1));
    assert_at_rest(&d, "closed: nothing armed is left");
    let seeked = wakeups_over_seeked(&d, &players[0]);
    assert_eq!(seeked, 0, "closed: the Seeked rule went with the popup ({seeked} wake-ups)");
}

/// The active player vanishing moves the popup to the next one; the last one vanishing closes it.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn the_popup_moves_to_the_next_player_then_closes_when_none_is_left() {
    let (_bus, sway, _hypr, d, mut players) = media_bar("media-gone", 1, &["beta"]);
    // beta, the latest to play, is active; once it pauses, lumen is, and the bar shows its title.
    let shown = sway.screenshot("HEADLESS-1").map(|s| media_cells(&s)).unwrap();
    players[1].set_status("Paused");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| media_cells(s) != shown), "the bar never moved to lumen: {:?}", d.log());
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    // The bar already shows lumen (the active player); the popup follows it.
    assert!(d.wait_for("media popup shown", DELAY), "lumen active: {:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    let before = sway.screenshot("HEADLESS-1").map(|s| popup_title(&s)).unwrap();
    players.remove(0).kill(); // lumen
    // The title row repainted with beta's track ("Second Song"), still in the accent: still open.
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| {
            let t = popup_title(s);
            t.contains(&accent) && t != before
        }),
        "beta's title never drawn: {:?}",
        d.log()
    );
    assert_eq!(d.count("popup closed"), 0, "beta is left: the popup shows it: {:?}", d.log());
    players.remove(0).kill(); // beta
    assert!(d.wait_for("popup closed (player gone)", DELAY), "{:?}", d.log());
}

/// A player chosen in the popup takes the bar too: the pin changes the active player with no
/// D-Bus signal, and the bar's media cells repaint (the view is not rebuilt at
/// every popup refresh, the pin hands it over itself).
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn a_player_chosen_in_the_popup_takes_the_bar() {
    let (_bus, sway, _hypr, d, players) = media_bar("media-pin", 1, &["beta"]);
    players[1].set_status("Paused"); // lumen plays: it is the active one
    sway.click(MEDIA_AT.0, MEDIA_AT.1, "button1");
    // The bar already shows lumen (the active player); the popup follows it.
    assert!(d.wait_for("media popup shown", DELAY), "lumen active: {:?}", d.log());
    // media_bar's theme: catppuccin dark. Playing, the module takes the purple; paused, muted.
    let purple = rgb(preset("catppuccin").unwrap().dark.hues.purple);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| media_cells(s).contains(&purple)), "lumen playing: {:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    // Rows: title, artist, time, buttons, separator, lumen, beta (row 6).
    let (x, y) = popup_cell(0, 3, 6);
    sway.click(x, y, "button1");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| !media_cells(s).contains(&purple)), "the bar never showed beta paused: {:?}", d.log());
    assert_eq!(d.count("popup closed"), 0, "the pin keeps the popup open: {:?}", d.log());
}

/// The popup open on one output while the bars restyle. Every bar shares one
/// placement, so a switch to floating moves the popup's own bar too: it closes once, by its own
/// parent's identity, with its timer and Seeked rule gone. A style change that keeps the placement
/// leaves it open and ticking.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn a_restyle_closes_the_media_popup_on_the_second_output_once() {
    let (_bus, sway, _hypr, d, players) = media_bar("media-restyle", 2, &[]);
    sway.command("output HEADLESS-1 pos 0 0");
    sway.command("output HEADLESS-2 pos 3000 0");
    thread::sleep(Duration::from_millis(500));
    sway.click(3000 + MEDIA_AT.0, MEDIA_AT.1, "button1");
    assert!(d.wait_for("media popup shown", DELAY), "{:?}", d.log());
    let config = sway.runtime.join("config/alpheus");
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"floating\"\n");
    assert!(d.wait_for("popup closed (restyled)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("popup closed"), 1, "closed once, though both bars moved: {:?}", d.log());
    sway.hover(640, 400);
    assert_at_rest(&d, "the timer went with the popup");
    assert_eq!(wakeups_over_seeked(&d, &players[0]), 0, "and the Seeked rule");
    // Floating: the bar 6 px down and in.
    sway.click(3000 + MEDIA_AT.0 + 6, MEDIA_AT.1 + 6, "button1");
    assert!(d.wait_for_count("media popup shown", 2, DELAY), "{:?}", d.log());
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"floating\"\nmodule_colors = \"full\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, module colours full", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("popup closed"), 1, "the same placement: the popup stays: {:?}", d.log());
    assert!(wakeups_over_5_s(&d) >= 4, "and keeps ticking");
}
