//! The resources popup and the privacy indicators.

use super::*;

// ---- The resources popup. The daemon reads the host's real /proc and
// /sys, so only the memory graph is looked for: it has a point on any machine. ----

/// The resources module's bar (catppuccin dark): the module alone, a reading every second, a fake
/// monitor recording its calls first on the daemon's PATH (never the real btop or foot).
fn resources_daemon(name: &str) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    fake_recorder(&sway, "fake-monitor");
    let bar = "modules = [\"resources\"]\n[resources]\ninterval = 1\n[actions]\nresources = [\"fake-monitor\", \"--x\"]\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(bar), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300)); // configured and drawn
    (sway, hypr, d)
}

/// Waits until the resources popup is on screen: its background fills a good part of the area under
/// the module ("resources popup shown" comes before the configure and the first buffer).
fn resources_drawn(sway: &Sway, d: &Daemon) {
    let bg = rgb(preset("catppuccin").unwrap().dark.popup_bg);
    let filled = |s: &Ppm| (29..80).flat_map(|y| (14..60).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(bg)).count() > 300;
    assert!(sway.wait_for_screen("HEADLESS-1", filled), "the resources popup drawn: {:?}", d.log());
}

/// The resources popup opened by a click on the module, and drawn.
fn resources_open(sway: &Sway, d: &Daemon, n: usize) {
    sway.click(POWER_AT.0, POWER_AT.1, "button1");
    assert!(d.wait_for_count("resources popup shown (cpu memory temperature)", n, DELAY), "{:?}", d.log());
    resources_drawn(sway, d);
}

/// A left click opens the popup; after a few readings the memory
/// graph (its row, two cell rows under the Memory line) holds the yellow hue's body and line; a
/// second click closes it.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn resources_a_click_opens_the_popup_with_graphs() {
    let (sway, _hypr, d) = resources_daemon("resources-open");
    resources_open(&sway, &d, 1);
    let dark = preset("catppuccin").unwrap().dark;
    let (yellow, bg) = (dark.hues.yellow, dark.popup_bg);
    // The painter's body: the hue at 40 % over the popup background, per channel, rounded.
    let mix = |c: u8, b: u8| ((u32::from(c) * 40 + u32::from(b) * 60 + 50) / 100) as u8;
    let (line, body) = (rgb(yellow), [mix(yellow.0, bg.0), mix(yellow.1, bg.1), mix(yellow.2, bg.2)]);
    // Rows 5 and 6 of the box (22 px each, under the 22 px bar and the frame's ≈ 7 px): the columns
    // holding the graph's ink, so a graph that stopped repainting shows as no growth.
    let columns = |s: &Ppm| (0..400).filter(|&x| (143..180).any(|y| matches!(s.at(x, y), Some(c) if c == line || c == body))).count();
    let inked = |s: &Ppm| {
        (143..180)
            .flat_map(|y| (0..400).map(move |x| (x, y)))
            .filter(|&(x, y)| matches!(s.at(x, y), Some(c) if c == line || c == body))
            .count()
            > 60
    };
    assert!(sway.wait_for_screen("HEADLESS-1", inked), "the memory graph's ink: {:?}", d.log());
    let at_open = columns(&sway.screenshot("HEADLESS-1").expect("a screenshot"));
    // Interval 1: three more readings push the newest point further left of the right edge.
    thread::sleep(Duration::from_secs(3));
    let later = columns(&sway.screenshot("HEADLESS-1").expect("a screenshot"));
    assert!(later > at_open, "the graph did not grow: {at_open} inked columns at open, {later} 3 s later: {:?}", d.log());
    sway.click(POWER_AT.0, POWER_AT.1, "button1");
    assert!(d.wait_for("popup closed (outside click)", DELAY), "{:?}", d.log());
}

/// `Monitor…` is selected at open (↓ keeps it there, no wrap), Enter runs the command through the fake and
/// closes the popup; the log names the monitor, never its command.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn resources_down_enter_runs_the_monitor() {
    let (sway, _hypr, d) = resources_daemon("resources-enter");
    resources_open(&sway, &d, 1);
    keys(&sway, &["Down", "Return"]);
    assert!(wait_for_call(&sway, "fake-monitor", "fake-monitor --x"), "{:?} {:?}", recorded(&sway, "fake-monitor"), d.log());
    assert!(d.wait_for("resources: monitor", DELAY), "{:?}", d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("fake-monitor")), "the command never reaches the log: {:?}", d.log());
}

/// A left press on the `Monitor…` row runs the command through the fake and closes the popup, and
/// a press on the row above it (a blank one) does nothing: the pointer's cell row is the popup's
/// own row, counted from its header. The box's rows are 22 px each under the 22 px bar and the
/// frame's ≈ 7 px, so row 11 (`Monitor…`) is at y 271 to 293.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn resources_a_left_press_on_the_monitor_row_runs_it() {
    let (sway, _hypr, d) = resources_daemon("resources-press");
    resources_open(&sway, &d, 1);
    sway.click(60, 260, "button1");
    thread::sleep(Duration::from_millis(500));
    assert!(recorded(&sway, "fake-monitor").is_empty(), "the blank row above Monitor… ran nothing: {:?}", d.log());
    sway.click(60, 282, "button1");
    assert!(wait_for_call(&sway, "fake-monitor", "fake-monitor --x"), "{:?} {:?}", recorded(&sway, "fake-monitor"), d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
}

/// Escape closes the popup; a right click on the module then runs the
/// monitor once and opens no popup.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn resources_escape_closes_and_right_click_runs_the_monitor() {
    let (sway, _hypr, d) = resources_daemon("resources-right");
    resources_open(&sway, &d, 1);
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    assert!(recorded(&sway, "fake-monitor").is_empty(), "the left click ran nothing");
    assert_eq!(d.count("resources: monitor"), 0, "nor logged the monitor entry: {:?}", d.log());
    sway.click(POWER_AT.0, POWER_AT.1, "button3");
    assert!(wait_for_call(&sway, "fake-monitor", "fake-monitor --x"), "{:?} {:?}", recorded(&sway, "fake-monitor"), d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(recorded(&sway, "fake-monitor").len(), 1, "one call");
    assert_eq!(d.count("resources popup shown"), 1, "no popup for the right click: {:?}", d.log());
}

// ---- The privacy indicators. The fake pw-dump is `Fifo`, the batches
// synthetic (`capture_delta`); wpctl a fake recorder; the compositor the fake Hyprland. ----

/// A daemon with the default modules (privacy among them) on one output,
/// catppuccin dark with `module_colors = "none"`: no other module paints a hue, so a pixel in
/// orange, green or red on the bar is a privacy glyph (they keep their hue whatever
/// `module_colors` says). The temperature sensor named matches none: never the machine's own, hot
/// under a build and then drawn in the error colour, catppuccin's red. The fake wpctl records the
/// middle click. `modules`: a `modules = […]` line, or "" for the default ones. Returned once the
/// bar is placed and pw-dump's initial state is read, with no glyph drawn yet.
fn privacy_daemon(name: &str, modules: &str) -> (Sway, FakeHyprland, Daemon) {
    privacy_daemon_with(name, modules, "", &[privacy_orange(), privacy_red()])
}

/// The microphone lit by `firefox` (node 200, link 300); returns the glyph's x.
fn firefox_records(sway: &Sway, d: &Daemon) -> u32 {
    pw_dump_send(&sway.runtime, &capture_delta(200, "firefox", "running", 300, true));
    wait_for_the_glyph(sway, d, privacy_orange())
}

/// Waits until the privacy popup is on screen: its heading's glyph (orange, below the bar), then,
/// one 22 px row down, a name 7 cells wide starting 4 cells to the right of the heading's glyph
/// (`    firefox`), before the popup's right frame. "privacy popup shown" is logged before the
/// configure and the first buffer: a key or click in that gap is lost.
fn wait_for_the_privacy_popup(sway: &Sway, d: &Daemon) {
    wait_for_the_privacy_popup_in(sway, d, privacy_orange(), 45..=70);
}

/// A recording stream lights the microphone in orange; its removal hides
/// it after the 0.5 s off-delay, through the timer (never a later message).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_a_recording_stream_shows_the_microphone_then_it_goes() {
    let (sway, _hypr, d) = privacy_daemon("privacy-mic", "");
    firefox_records(&sway, &d);
    let sent = Instant::now();
    pw_dump_send(&sway.runtime, &capture_gone(200, 300));
    let gone = glyph_gone_after(&sway, privacy_orange(), sent);
    assert!(gone.is_some_and(|t| t >= Duration::from_millis(400)), "kept through the off-delay: {gone:?} {:?}", d.log());
    assert!(gone.is_some_and(|t| t <= Duration::from_secs(2)), "gone after the off-delay: {gone:?} {:?}", d.log());
}

/// A meter (`stream.monitor`) linked and running never lights it.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_a_meter_never_lights_it() {
    let (sway, _hypr, d) = privacy_daemon("privacy-meter", "");
    let meter = capture_delta(201, "pavucontrol", "running", 301, true)
        .replace(r#""application.name":"pavucontrol""#, r#""application.name":"pavucontrol","stream.monitor":"true""#);
    assert!(meter.contains("stream.monitor"), "{meter}");
    pw_dump_send(&sway.runtime, &meter);
    thread::sleep(Duration::from_secs(1));
    let shot = sway.screenshot("HEADLESS-1").expect("grim");
    assert_eq!(on_the_bar(&shot, privacy_orange()), None, "a meter is no recording: {:?}", d.log());
    // A recorder sent after it lights the glyph: the meter's batch, through the same pipe first, was read.
    firefox_records(&sway, &d);
}

/// A left click opens the popup listing the app; Escape closes it; a middle
/// click toggles the default source's mute through wpctl.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn privacy_left_click_lists_the_app_and_middle_click_mutes() {
    let (sway, _hypr, d) = privacy_daemon("privacy-click", "");
    let x = firefox_records(&sway, &d);
    sway.click(x, MIDDLE, "button1");
    assert!(d.wait_for("privacy popup shown", DELAY), "{:?}", d.log());
    wait_for_the_privacy_popup(&sway, &d);
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(recorded(&sway, "wpctl").is_empty(), "neither the click nor Escape ran wpctl");
    sway.click(x, MIDDLE, "button2");
    assert!(wait_for_call(&sway, "wpctl", "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"), "{:?} {:?}", recorded(&sway, "wpctl"), d.log());
    assert_eq!(d.count("privacy popup shown"), 1, "the middle click opens nothing: {:?}", d.log());
}

/// The open popup stays through the off-delay, a capture
/// back within it keeps it open, and once the capture ends for good it closes with
/// "nothing captured" no sooner than the delay; then nothing wakes (the timer went with it).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn privacy_the_popup_closes_when_the_capture_ends() {
    let (sway, _hypr, d) = privacy_daemon("privacy-close", PRIVACY_REST_BAR);
    let x = firefox_records(&sway, &d);
    sway.click(x, MIDDLE, "button1");
    assert!(d.wait_for("privacy popup shown", DELAY), "{:?}", d.log());
    wait_for_the_privacy_popup(&sway, &d);
    // Gone, then back at once: well inside the off-delay.
    pw_dump_send(&sway.runtime, &capture_gone(200, 300));
    pw_dump_send(&sway.runtime, &capture_delta(200, "firefox", "running", 300, true));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("popup closed"), 0, "back within the delay: still open: {:?}", d.log());
    let sent = Instant::now();
    pw_dump_send(&sway.runtime, &capture_gone(200, 300));
    assert!(d.wait_for("popup closed (nothing captured)", DELAY), "{:?}", d.log());
    let closed = sent.elapsed();
    assert!(closed >= Duration::from_millis(400), "open through the off-delay, closed after {closed:?}: {:?}", d.log());
    assert_eq!(on_the_bar(&sway.screenshot("HEADLESS-1").expect("grim"), privacy_orange()), None, "the glyph went too");
    assert_at_rest(&d, "the popup closed, nothing pending: no timer");
}

/// Hyprland's screencast events light the screen glyph in red; the release
/// counts after its 1 s hold, then the 0.5 s off-delay.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_hyprland_screencast_lights_the_screen() {
    let (sway, hypr, d) = privacy_daemon("privacy-cast", "");
    assert!(wait_until(|| hypr.write("screencast>>1,monitor\n")), "the daemon never connected to the fake Hyprland: {:?}", d.log());
    wait_for_the_glyph(&sway, &d, privacy_red());
    let sent = Instant::now();
    assert!(hypr.write("screencast>>0,monitor\n"));
    let gone = glyph_gone_after(&sway, privacy_red(), sent);
    assert!(gone.is_some_and(|t| t >= Duration::from_millis(1300)), "held, then delayed: {gone:?} {:?}", d.log());
    assert!(gone.is_some_and(|t| t <= Duration::from_secs(3)), "gone within 3 s: {gone:?} {:?}", d.log());
}

const SHARING_BAR: &str = "modules = [\"privacy\", \"notifications\", \"clock\"]\n";
const SHARING_ON: &str = "[notifications]\ndnd_while_sharing = true\n";

fn sharing_daemon(name: &str, extra: &str) -> (Sway, FakeHyprland, Daemon) {
    let (sway, hypr, d) = privacy_daemon_with(name, SHARING_BAR, extra, &[privacy_orange(), privacy_red()]);
    assert!(wait_until(|| hypr.write("screencast>>0,monitor\n")), "the daemon never connected to the fake Hyprland: {:?}", d.log());
    (sway, hypr, d)
}

/// A screencast turns do-not-disturb on, its end turns it off.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn dnd_while_sharing_follows_a_hyprland_screencast() {
    let (sway, hypr, d) = sharing_daemon("dnd-sharing", SHARING_ON);
    let file = sway.runtime.join("state/alpheus/dnd");
    assert!(hypr.write("screencast>>1,monitor\n"));
    assert!(d.wait_for("notifications: do not disturb on (screen shared)", DELAY), "{:?}", d.log());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "sharing\n");
    assert!(hypr.write("screencast>>0,monitor\n"));
    assert!(d.wait_for("do not disturb off (screen sharing ended)", DELAY), "{:?}", d.log());
    assert!(!file.exists(), "the file is gone");
}

/// A timed do-not-disturb that ends while a screen is shared
/// hands over to sharing, so it stays on, and the cast's end turns it off.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_timed_dnd_ending_during_a_share_hands_over_to_sharing() {
    let (sway, hypr, d) = {
        let name = "dnd-timed-share";
        let (sway, hypr, d) = privacy_daemon_before(name, SHARING_BAR, SHARING_ON, &[privacy_orange(), privacy_red()], |sway| {
            write_dnd_file(sway, &format!("until {}\n", unix_now() + 20));
        });
        (sway, hypr, d)
    };
    let file = sway.runtime.join("state/alpheus/dnd");
    assert!(wait_until(|| hypr.write("screencast>>0,monitor\n")), "the daemon never connected to the fake Hyprland: {:?}", d.log());
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("until "), "timed at start: {:?}", d.log());
    assert!(hypr.write("screencast>>1,monitor\n"));
    wait_for_the_glyph(&sway, &d, privacy_red());
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("until "), "still timed while the share runs: {:?}", d.log());
    assert!(d.wait_for("notifications: do not disturb on (screen shared)", Duration::from_secs(25)), "{:?}", d.log());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "sharing\n");
    assert_eq!(d.count("do not disturb off"), 0, "handed over, never off: {:?}", d.log());
    assert!(hypr.write("screencast>>0,monitor\n"));
    assert!(d.wait_for("do not disturb off (screen sharing ended)", DELAY), "{:?}", d.log());
    assert!(!file.exists(), "the cast's end turned it off: {:?}", d.log());
}

/// The user's word wins over the capture, either way (see "The user's choice wins over a capture" in
/// `docs/decisions.md`).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn the_users_choice_wins_over_sharing() {
    let (sway, hypr, d) = sharing_daemon("dnd-user-wins", SHARING_ON);
    let file = sway.runtime.join("state/alpheus/dnd");
    // Off by hand during a cast: the end leaves it off, and says nothing.
    assert!(hypr.write("screencast>>1,monitor\n"));
    assert!(d.wait_for("do not disturb on (screen shared)", DELAY), "{:?}", d.log());
    assert_eq!(script(&sway, &["--dnd", "off"], "").join().unwrap().0, EXIT_OK);
    // Another change of what the bar shows while the cast goes on: an edge, not a level, so the
    // cast does not turn it back on.
    firefox_records(&sway, &d);
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("(screen shared)"), 1, "an edge, never a level: {:?}", d.log());
    assert!(!file.exists(), "off by hand, off still: {:?}", d.log());
    assert!(hypr.write("screencast>>0,monitor\n"));
    thread::sleep(Duration::from_secs(3));
    assert_eq!(d.count("screen sharing ended"), 0, "{:?}", d.log());
    assert!(!file.exists(), "still off: {:?}", d.log());
    pw_dump_send(&sway.runtime, &capture_gone(200, 300));
    assert!(glyph_gone_after(&sway, privacy_orange(), Instant::now()).is_some(), "{:?}", d.log());
    // On by hand during a cast (the cast turned it on, then the user said on): the end keeps it.
    assert!(hypr.write("screencast>>1,monitor\n"));
    assert!(d.wait_for_count("do not disturb on (screen shared)", 2, DELAY), "{:?}", d.log());
    assert_eq!(script(&sway, &["--dnd", "on"], "").join().unwrap().0, EXIT_OK);
    assert!(hypr.write("screencast>>0,monitor\n"));
    thread::sleep(Duration::from_secs(3));
    assert_eq!(d.count("screen sharing ended"), 0, "{:?}", d.log());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "", "still on, untimed: {:?}", d.log());
}

/// The option needs `notifications` too (`dnd_load` runs only with it): without the module, a
/// screencast leaves do-not-disturb alone, and nothing is written.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn sharing_without_the_notifications_module_leaves_dnd_alone() {
    let (sway, hypr, d) =
        privacy_daemon_with("dnd-no-module", "modules = [\"privacy\", \"clock\"]\n", SHARING_ON, &[privacy_orange(), privacy_red()]);
    assert!(wait_until(|| hypr.write("screencast>>0,monitor\n")), "the daemon never connected to the fake Hyprland: {:?}", d.log());
    assert!(hypr.write("screencast>>1,monitor\n"));
    wait_for_the_glyph(&sway, &d, privacy_red());
    thread::sleep(Duration::from_secs(2));
    assert_eq!(d.count("screen shared"), 0, "{:?}", d.log());
    assert!(!sway.runtime.join("state/alpheus/dnd").exists());
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn without_the_option_a_screencast_leaves_dnd_alone() {
    let (sway, hypr, d) = sharing_daemon("dnd-no-option", "");
    assert!(hypr.write("screencast>>1,monitor\n"));
    thread::sleep(Duration::from_secs(3));
    assert_eq!(d.count("screen shared"), 0, "{:?}", d.log());
    assert!(!sway.runtime.join("state/alpheus/dnd").exists());
}

/// Once a capture ended and its glyph went, the loop sleeps (no timer left).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_at_rest_no_wakeups_after_a_capture() {
    let (sway, _hypr, d) = privacy_daemon("privacy-rest", PRIVACY_REST_BAR);
    firefox_records(&sway, &d);
    pw_dump_send(&sway.runtime, &capture_gone(200, 300));
    assert!(glyph_gone_after(&sway, privacy_orange(), Instant::now()).is_some(), "{:?}", d.log());
    assert_at_rest(&d, "nothing pending: no timer");
}

// ---- The camera opened outside PipeWire. Fake `/dev` and `/proc` trees in a
// temporary directory, handed to the daemon through `[privacy] dev_dir` and `proc_dir`. ----

/// A fake `dev/video0` (a plain file) and a fake `proc`, both below one guard.
struct FakeCam {
    root: alpheus_common::temp_path::TempPath,
}

impl FakeCam {
    fn new(name: &str) -> FakeCam {
        let root = alpheus_common::temp_path::TempPath::dir(name);
        std::fs::create_dir_all(root.join("dev")).unwrap();
        std::fs::create_dir_all(root.join("proc")).unwrap();
        std::fs::write(root.join("dev/video0"), "").unwrap();
        FakeCam { root }
    }

    /// The `[privacy]` section that points the daemon at the fake trees.
    fn toml(&self) -> String {
        format!("[privacy]\ndev_dir = \"{}\"\nproc_dir = \"{}\"\n", self.root.join("dev").display(), self.root.join("proc").display())
    }

    /// Process 4242, `fakecam`, holds `video0` on its descriptor 3. No event: see `trigger`.
    fn hold(&self) {
        let fd = self.root.join("proc/4242/fd");
        std::fs::create_dir_all(&fd).unwrap();
        std::fs::write(self.root.join("proc/4242/comm"), "fakecam\n").unwrap();
        std::os::unix::fs::symlink(self.root.join("dev/video0"), fd.join("3")).unwrap();
    }

    fn release(&self) {
        std::fs::remove_dir_all(self.root.join("proc/4242")).unwrap();
    }

    /// An open and a close of the node: what the daemon's watch sees of any holder change.
    fn trigger(&self) {
        drop(std::fs::File::open(self.root.join("dev/video0")).unwrap());
    }
}

/// The camera tests' daemon: only the modules the glyph needs (no other green on the bar), the fake
/// trees, and, once up, no orange nor red; no green either unless `held`.
fn privacy_camera_daemon(name: &str, cam: &FakeCam, held: bool) -> (Sway, FakeHyprland, Daemon) {
    let quiet: &[[u8; 3]] = if held { &[privacy_orange(), privacy_red()] } else { &[privacy_orange(), privacy_red(), privacy_green()] };
    let out = privacy_daemon_with(name, PRIVACY_REST_BAR, &cam.toml(), quiet);
    assert!(out.2.wait_for("privacy: watching 1 video device(s)", DELAY), "{:?}", out.2.log());
    out
}

/// A holder plus one open and close lights the camera in green
/// within a second; once it is gone and a trigger follows, the glyph goes within 1.5 s (the 300 ms
/// debounce, the 0.5 s off-delay).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_a_camera_opened_directly_shows_then_goes() {
    let cam = FakeCam::new("privacy-direct");
    let (sway, _hypr, d) = privacy_camera_daemon("privacy-direct", &cam, false);
    cam.hold();
    let sent = Instant::now();
    cam.trigger();
    wait_for_the_glyph(&sway, &d, privacy_green());
    assert!(sent.elapsed() <= Duration::from_secs(1), "shown within 1 s: {:?} {:?}", sent.elapsed(), d.log());
    cam.release();
    let sent = Instant::now();
    cam.trigger();
    let gone = glyph_gone_after(&sway, privacy_green(), sent);
    assert!(gone.is_some_and(|t| t <= Duration::from_millis(1500)), "gone within 1.5 s: {gone:?} {:?}", d.log());
}

/// A camera held before the daemon starts lights at once, with no event.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_a_camera_held_before_start_shows() {
    let cam = FakeCam::new("privacy-held");
    cam.hold();
    let (sway, _hypr, d) = privacy_camera_daemon("privacy-held", &cam, true);
    wait_for_the_glyph(&sway, &d, privacy_green());
}

/// An open and close with nobody holding the node lights nothing, whatever the scan
/// timing (after the 300 ms debounce, and past it).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_a_camera_blip_lights_nothing() {
    let cam = FakeCam::new("privacy-blip");
    let (sway, _hypr, d) = privacy_camera_daemon("privacy-blip", &cam, false);
    cam.trigger();
    for ms in [400, 400] {
        thread::sleep(Duration::from_millis(ms));
        let shot = sway.screenshot("HEADLESS-1").expect("grim");
        assert_eq!(on_the_bar(&shot, privacy_green()), None, "a blip lights nothing: {:?}", d.log());
    }
    // The watch was alive all along: a real holder, then a trigger, lights it.
    cam.hold();
    cam.trigger();
    wait_for_the_glyph(&sway, &d, privacy_green());
}

/// The harness points every daemon's camera watch at empty directories: a default test daemon
/// watches no device (never the machine's /dev), and the camera glyph stays dark.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn privacy_a_default_test_daemon_watches_no_real_device() {
    let (sway, _hypr, d) = privacy_daemon_with("privacy-guard", "", "", &[privacy_orange(), privacy_red(), privacy_green()]);
    assert!(d.wait_for("privacy: watching 0 video device(s)", DELAY), "{:?}", d.log());
    drop(sway);
}

/// The popup names a direct holder under the camera heading.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn privacy_the_popup_names_a_direct_camera() {
    let cam = FakeCam::new("privacy-popup");
    cam.hold();
    let (sway, _hypr, d) = privacy_camera_daemon("privacy-popup", &cam, true);
    let x = wait_for_the_glyph(&sway, &d, privacy_green());
    sway.click(x, MIDDLE, "button1");
    assert!(d.wait_for("privacy popup shown", DELAY), "{:?}", d.log());
    // `fakecam` measures 57 px; `(unnamed)`, 9 cells, 63.
    wait_for_the_privacy_popup_in(&sway, &d, privacy_green(), 52..=60);
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
}
