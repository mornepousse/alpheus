//! The on-screen display.

use super::*;

// ---- The OSD. The fake pw-dump is `Fifo`; the backlight a fake tree
// under the test's runtime directory, never /sys. ----

/// A volume change shows the pill bottom centre, `margin` px above the edge, on
/// the focused output only; it goes `timeout_ms` after the change.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_a_volume_change_shows_the_pill_bottom_centre_then_it_goes() {
    let (sway, _hypr, d) = osd_daemon("osd-place", 2, "", |_| ());
    sway.command("output HEADLESS-1 pos 0 0");
    sway.command("output HEADLESS-2 pos 3000 0");
    for o in ["HEADLESS-1", "HEADLESS-2"] {
        assert_eq!(osd_box(&sway.screenshot(o).expect("grim")), None, "{o}: the checks bite only if no pill is there yet");
    }
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface on HEADLESS-2: volume 90%", DELAY), "the fixture's focused output: {:?}", d.log());
    let shown = Instant::now();
    assert!(
        sway.wait_for_screen("HEADLESS-2", |s| osd_box(s)
            .is_some_and(|(gap, l, r)| (48..=52).contains(&gap) && (l + r).abs_diff(s.width) <= 4)),
        "48 px above the bottom edge (plus the frame's stroke), centred: {:?}",
        d.log()
    );
    assert_eq!(osd_box(&sway.screenshot("HEADLESS-1").expect("grim")), None, "nothing on the other output");
    assert!(d.wait_for("osd surface dropped (timeout, 1 shown)", DELAY), "{:?}", d.log());
    let after = shown.elapsed();
    assert!(after >= Duration::from_millis(1000) && after <= Duration::from_millis(2500), "gone {after:?} after it showed (timeout 1.3 s)");
    assert!(sway.wait_for_screen("HEADLESS-2", |s| osd_box(s).is_none()), "gone from the screen too");
}

/// The state pw-dump starts with is the baseline; nothing shows.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_the_start_up_state_shows_nothing() {
    let (sway, _hypr, d) = osd_daemon("osd-start", 1, "", |_| ());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("osd surface on"), 0, "the first dump is the baseline: {:?}", d.log());
    assert_eq!(osd_box(&sway.screenshot("HEADLESS-1").expect("grim")), None);
}

/// A held key (30 changes at 25 Hz) keeps ONE pill up, its content replaced, then it
/// goes once, `timeout_ms` after the last change.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_a_held_key_keeps_one_pill_up_until_the_last_change() {
    let (sway, _hypr, d) = osd_daemon("osd-held", 1, "", |_| ());
    for n in 0..30u32 {
        pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 40 + n, false));
        thread::sleep(Duration::from_millis(40));
    }
    let last = Instant::now();
    assert!(d.wait_for("osd surface dropped (timeout, 30 shown)", DELAY), "{:?}", d.log());
    let gone = last.elapsed();
    assert!(gone >= Duration::from_millis(1000), "it stayed {gone:?} after the last change (timeout 1.3 s)");
    assert_eq!(d.count("osd surface on"), 1, "one surface for the whole hold: {:?}", d.log());
}

/// The input region is empty. A click on the pill never reaches it, and leaves it
/// alone.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_the_pill_never_takes_a_click() {
    let (sway, _hypr, d) = osd_daemon("osd-click", 1, "timeout_ms = 5000\n", |_| ());
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    let found = Cell::new(None);
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| {
            found.set(osd_box(s).map(|b| (b, s.height)));
            found.get().is_some()
        }),
        "{:?}",
        d.log()
    );
    let ((gap, left, right), height) = found.get().unwrap();
    let (x, y) = (u32::midpoint(left, right), height - 1 - gap - 10);
    sway.hover(x, y);
    sway.click(x, y, "button1");
    sway.click(x, y, "button3");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("osd: a pointer event reached the pill"), 0, "its input region is empty: {:?}", d.log());
    assert_eq!(d.count("osd surface dropped"), 0, "and the clicks left it alone");
}

/// The microphone's mute shows its pill, its level never does. A switch of the default sink shows its
/// name and level, the fixture's speaker at 94 %.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_the_microphone_and_a_default_sink_switch_show_their_pills() {
    // The pill's timeout is not what this test measures: a long one keeps it on screen while it looks.
    let (sway, _hypr, d) = osd_daemon("osd-mic", 1, "timeout_ms = 5000\n", |_| ());
    // A call's gain control moving the microphone's level shows nothing (decisions.md, "The
    // microphone pill shows only when its mute flips").
    for level in [80, 65, 90] {
        pw_dump_send(&sway.runtime, &volume_delta(AG06_SOURCE, level, false));
    }
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("osd surface on"), 0, "a microphone level alone: {:?}", d.log());
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SOURCE, 100, true));
    assert!(d.wait_for("mic 100% muted", DELAY), "{:?}", d.log());
    assert!(d.wait_for("osd surface dropped (timeout, 1 shown)", DELAY), "{:?}", d.log());
    pw_dump_send(&sway.runtime, &default_sink_delta(SPEAKER_SINK));
    assert!(d.wait_for("default sink changed, 94%", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| osd_box(s).is_some()), "{:?}", d.log());
}

/// A change while the pill shows repaints its level on the same surface. The lit
/// part of the bar is counted in the accent colour, below the screen's middle: the bar's own volume
/// gauge, at the top, is never counted.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_a_change_while_shown_repaints_the_level() {
    let (sway, _hypr, d) = osd_daemon("osd-level", 1, "timeout_ms = 5000\n", |_| ());
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    let lit = |s: &Ppm| -> usize { (s.height / 2..s.height).map(|y| (0..s.width).filter(|&x| s.at(x, y) == Some(accent)).count()).sum() };
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 10, false));
    let low = Cell::new(0);
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| {
            low.set(lit(s));
            osd_box(s).is_some() && low.get() > 0
        }),
        "{:?}",
        d.log()
    );
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 100, false));
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| lit(s) > 3 * low.get()),
        "10 % lights 2 of 25 cells, 100 % all of them: {} px lit at 10 %: {:?}",
        low.get(),
        d.log()
    );
    assert_eq!(d.count("osd surface on"), 1, "the same surface");
}

/// A theme change while the pill shows repaints it in place.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_a_theme_change_repaints_the_shown_pill() {
    let (sway, _hypr, d) = osd_daemon("osd-theme", 1, "timeout_ms = 5000\n", |_| ());
    let config = sway.runtime.join("config/alpheus");
    let (old, new) = (popup_bg("catppuccin"), popup_bg("gruvbox"));
    assert_ne!(old, new);
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| osd_box_in(s, old).is_some()), "{:?}", d.log());
    write_atomically(&config, "theme.toml", "theme = \"gruvbox\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: gruvbox, dark", DELAY), "{:?}", d.log());
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| osd_box_in(s, new).is_some() && osd_box_in(s, old).is_none()),
        "repainted: {:?}",
        d.log()
    );
    assert_eq!(d.count("osd surface on"), 1, "in place, never recreated");
}

/// At rest nothing is mapped and the loop never wakes, before any pill
/// and once one went (the CPU checked too: a spin makes no wake-up).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_no_wakeup_at_rest_before_or_after_a_pill() {
    let (sway, _hypr, d) = osd_daemon("osd-rest", 1, "", |_| ());
    sway.hover(20, 400);
    assert_at_rest(&d, "nothing shown yet");
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    assert_at_rest(&d, "the pill gone: no timer left");
}

/// Without `osd` in `modules`, the OSD is never fed: no baseline, no pill, though the
/// volume module's sound reaches the bar (its gauge repainted: the messages did get through).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_off_never_reads_the_sound() {
    let sway = Sway::start("osd-off", 1);
    let _hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    // The volume alone: nothing else on the bar may change its pixels (no clock).
    let toml = "modules = [\"volume\"]\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(toml), pw_dump: PwDump::Fifo, ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let band =
        |s: &Ppm| -> Vec<Option<[u8; 3]>> { (0..20).flat_map(|y| (0..s.width).map(move |x| (x, y))).map(|(x, y)| s.at(x, y)).collect() };
    // The initial dump drawn (the gauge's ink on the bar), and past what would be the OSD's
    // start-up grace.
    let bg = bar_bg("catppuccin");
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| band(s).iter().any(|p| p.is_some_and(|p| p != bg))),
        "the initial gauge is drawn: {:?}",
        d.log()
    );
    thread::sleep(GRACE_OVER);
    let before = sway.screenshot("HEADLESS-1").expect("grim");
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| band(s) != band(&before)), "the bar's gauge moved: {:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("osd: sound baseline"), 0, "the OSD heard nothing: {:?}", d.log());
    assert_eq!(d.count("osd surface"), 0, "{:?}", d.log());
    assert_eq!(osd_box(&sway.screenshot("HEADLESS-1").expect("grim")), None);
}

/// `alpheus-launch --osd brightness` reads the fake backlight once and shows its
/// level; the files are never written.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_the_brightness_verb_reads_the_fake_backlight_and_shows_the_pill() {
    // The pill's timeout is not what this test measures: a long one keeps it on screen while it looks.
    let (sway, _hypr, d) = osd_daemon("osd-bright", 1, "timeout_ms = 5000\n", |sway| {
        fake_backlight(sway, "intel_backlight", 9696, 19393);
    });
    let dir = sway.runtime.join("backlight/intel_backlight");
    let before = std::fs::metadata(dir.join("brightness")).unwrap().modified().unwrap();
    assert_eq!(osd_brightness(&sway), EXIT_OK);
    assert!(d.wait_for("brightness 50%", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| osd_box(s).is_some()), "{:?}", d.log());
    assert_eq!(std::fs::read_to_string(dir.join("brightness")).unwrap(), "9696\n", "read, never written");
    assert_eq!(std::fs::metadata(dir.join("brightness")).unwrap().modified().unwrap(), before);
}

/// A volume change while the brightness pill shows replaces its content on the same
/// surface and pushes its deadline back: it goes `timeout_ms` after the volume change, not after
/// the brightness. The volume lights more of the bar (90 % against 50 %), counted in the accent
/// below the screen's middle (the bar's own gauge, at the top, is never counted).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_a_volume_change_replaces_the_brightness_pill_and_pushes_its_deadline_back() {
    let (sway, _hypr, d) = osd_daemon("osd-replace", 1, "", |sway| {
        fake_backlight(sway, "intel_backlight", 9696, 19393);
    });
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    let lit = |s: &Ppm| -> usize { (s.height / 2..s.height).map(|y| (0..s.width).filter(|&x| s.at(x, y) == Some(accent)).count()).sum() };
    let asked = Instant::now();
    assert_eq!(osd_brightness(&sway), EXIT_OK);
    assert!(d.wait_for(": brightness 50%", DELAY), "{:?}", d.log());
    let brightness = Cell::new(0);
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| {
            brightness.set(lit(s));
            osd_box(s).is_some() && brightness.get() > 0
        }),
        "{:?}",
        d.log()
    );
    // Well inside the brightness pill's 1.3 s, late enough that its own deadline comes first.
    thread::sleep(Duration::from_millis(700).saturating_sub(asked.elapsed()));
    let changed = Instant::now();
    assert!(changed - asked < Duration::from_millis(1100), "the brightness pill may be gone already ({:?})", changed - asked);
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| lit(s) * 2 > brightness.get() * 3),
        "90 % lights more than 50 %: {} px lit at 50 %: {:?}",
        brightness.get(),
        d.log()
    );
    assert!(d.wait_for("osd surface dropped (timeout, 2 shown)", DELAY), "{:?}", d.log());
    let gone = changed.elapsed();
    assert!(gone >= Duration::from_millis(1000), "it went {gone:?} after the volume change (timeout 1.3 s): not pushed back");
    assert_eq!(d.count("osd surface on"), 1, "one surface, its content replaced: {:?}", d.log());
}

/// With no backlight device, or without the module, the verb answers Done (exit 0)
/// and nothing shows.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_without_a_backlight_or_the_module_the_verb_exits_0_and_shows_nothing() {
    let (sway, _hypr, d) = osd_daemon("osd-nobright", 1, "", |_| ());
    assert_eq!(osd_brightness(&sway), EXIT_OK, "no backlight device");
    assert!(d.wait_for("osd: no backlight device, nothing shown", DELAY), "{:?}", d.log());
    let off = Sway::start("osd-bright-off", 1);
    let _hypr_off = FakeHyprland::start_on_headless(&off.runtime, SIGNATURE);
    fake_backlight(&off, "intel_backlight", 9696, 19393);
    let toml = format!("modules = [\"workspaces\", \"clock\"]\n[osd]\nbacklight_dir = \"{}\"\n", off.runtime.join("backlight").display());
    let d_off = start_daemon_with(&off, &DaemonOptions { bar_toml: Some(&toml), ..DaemonOptions::default() });
    assert!(d_off.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d_off.log());
    assert_eq!(osd_brightness(&off), EXIT_OK, "the module off: exit 0 all the same");
    assert!(d_off.wait_for("the osd module is not in modules", DELAY), "{:?}", d_off.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!((d.count("osd surface on"), d_off.count("osd surface on")), (0, 0), "nothing shown");
}

/// The pill is made on the focused output and follows the focus only when its content changes
/// (decisions.md, "The pill follows the focused output only when its content changes"): the same
/// brightness asked again after the focus moved stays where it is; another content goes to the
/// focused output.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_the_pill_stays_put_when_the_focus_moves_until_its_content_changes() {
    let (sway, hypr, d) = osd_daemon("osd-focus", 2, "timeout_ms = 5000\n", |sway| {
        fake_backlight(sway, "intel_backlight", 9696, 19393);
    });
    sway.command("output HEADLESS-1 pos 0 0");
    sway.command("output HEADLESS-2 pos 3000 0");
    assert_eq!(osd_brightness(&sway), EXIT_OK);
    assert!(d.wait_for("osd surface on HEADLESS-2: brightness 50%", DELAY), "the fixture's focused output: {:?}", d.log());
    hypr.focus("HEADLESS-1");
    assert!(hypr.write("focusedmon>>HEADLESS-1,1\n"));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(osd_brightness(&sway), EXIT_OK, "the same row again");
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("osd surface on"), 1, "the focus alone moves nothing: {:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-2", |s| osd_box(s).is_some()), "still there: {:?}", d.log());
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface on HEADLESS-1: volume 90%", DELAY), "other content: to the focused output: {:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| osd_box(s).is_some()));
    assert!(sway.wait_for_screen("HEADLESS-2", |s| osd_box(s).is_none()), "and only there");
}

/// Another output's unplugging leaves the pill where it is.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_another_output_going_away_leaves_the_pill() {
    let (sway, _hypr, mut d) = osd_daemon("osd-unplug", 2, "timeout_ms = 5000\n", |_| ());
    sway.command("output HEADLESS-1 pos 0 0");
    sway.command("output HEADLESS-2 pos 3000 0");
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface on HEADLESS-2: volume 90%", DELAY), "the fixture's focused output: {:?}", d.log());
    sway.command("output HEADLESS-1 disable");
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("osd surface dropped"), 0, "the pill was on the other output: {:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-2", |s| osd_box(s).is_some()), "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(300)), None, "the daemon survives: {:?}", d.log());
}

/// The output the pill is on going away drops it. Sway may send the layer surface's `closed`
/// before the daemon sees the output removed, so either reason is accepted.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn osd_the_pills_own_output_going_away_drops_it() {
    let (sway, _hypr, mut d) = osd_daemon("osd-unplug-own", 2, "timeout_ms = 5000\n", |_| ());
    sway.command("output HEADLESS-1 pos 0 0");
    sway.command("output HEADLESS-2 pos 3000 0");
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(d.wait_for("osd surface on HEADLESS-2: volume 90%", DELAY), "the fixture's focused output: {:?}", d.log());
    sway.command("output HEADLESS-2 disable");
    assert!(d.wait_for("osd surface dropped (", DELAY), "the pill's own output went: {:?}", d.log());
    let log = d.log().join("\n");
    assert!(
        log.contains("osd surface dropped (output gone") || log.contains("osd surface dropped (closed by the compositor"),
        "either the output's removal or the compositor's close: {log}"
    );
    assert_eq!(d.count("osd surface dropped"), 1, "dropped once: {log}");
    assert_eq!(d.exit(Duration::from_millis(300)), None, "the daemon survives: {log}");
}

// ---- The OSD's passive kinds: Bluetooth, do-not-disturb, the power profile. ----

/// The OSD alone with `kinds`, on a private system bus that `serve` fills (a fake BlueZ, a fake
/// power-profiles-daemon); returned once the source's first state is the baseline and its grace is
/// over.
fn osd_passive_daemon<T>(name: &str, kinds: &str, serve: impl FnOnce(&PrivateBus) -> T) -> (PrivateBus, T, Sway, FakeHyprland, Daemon) {
    let bus = PrivateBus::start(name);
    let fake = serve(&bus);
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let toml = format!(
        "modules = [\"osd\", \"clock\"]\n[osd]\nkinds = {kinds}\nbacklight_dir = \"{}\"\n",
        sway.runtime.join("no-backlight").display()
    );
    let options =
        DaemonOptions { bar_toml: Some(&toml), system_bus: Some(&bus.address), pw_dump: PwDump::Fifo, ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    // The system bus read (the baseline), then past its grace.
    thread::sleep(Duration::from_millis(500) + GRACE_OVER);
    (bus, fake, sway, hypr, d)
}

/// A Bluetooth power flip shows its pill, off then on; a device connecting shows nothing. The pill
/// says on or off, never a device's name; and without a `volume` or `mic` kind the OSD reads no
/// pw-dump.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_a_bluetooth_flip_shows_its_pill() {
    let (_bus, bluez, _sway, _hypr, d) = osd_passive_daemon("osd-bt", "[\"bluetooth\"]", FakeBluez::serve);
    assert_eq!(d.count("osd surface on"), 0, "the first state is the baseline: {:?}", d.log());
    bluez.set_connected(CASQUE, true);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("osd surface on"), 0, "a device connecting is not a power flip: {:?}", d.log());
    bluez.set_powered(false);
    assert!(osd_shown(&d, "bluetooth off"), "{:?}", d.log());
    // A change while it shows replaces its content in place (no new surface line): the next one
    // after it went.
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    bluez.set_powered(true);
    assert!(osd_shown(&d, "bluetooth on"), "{:?}", d.log());
    assert!(no_device_logged(&d), "{:?}", d.log());
    assert_eq!(d.count("osd: sound baseline"), 0, "no pw-dump for a Bluetooth pill: {:?}", d.log());
}

/// A power profile change shows its pill; the log says it changed, never which profile.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_a_profile_change_shows_its_pill() {
    let (_bus, power, _sway, _hypr, d) =
        osd_passive_daemon("osd-profile", "[\"profile\"]", |bus| FakePowerProfiles::serve(bus, "balanced"));
    assert_eq!(d.count("osd surface on"), 0, "the first profile is the baseline: {:?}", d.log());
    power.set_active("performance");
    assert!(osd_shown(&d, "profile changed"), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.starts_with("osd") && l.contains("performance")), "{:?}", d.log());
}

/// `alpheus-launch --dnd toggle` shows the do-not-disturb pill, on then off.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_a_dnd_toggle_shows_its_pill() {
    let toml = "modules = [\"osd\", \"notifications\", \"clock\"]\n[osd]\nkinds = [\"dnd\"]\n";
    let (_bus, sway, _hypr, d, ()) = bell_daemon("osd-dnd", toml, |_| ());
    assert!(d.wait_for("bell: serving", DELAY), "{:?}", d.log());
    ready(&d);
    thread::sleep(GRACE_OVER);
    assert_eq!(d.count("osd surface on"), 0, "the first view while serving is the baseline: {:?}", d.log());
    assert_eq!(script(&sway, &["--dnd", "toggle"], "").join().unwrap().0, EXIT_OK);
    assert!(osd_shown(&d, "dnd on"), "{:?}", d.log());
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    assert_eq!(script(&sway, &["--dnd", "toggle"], "").join().unwrap().0, EXIT_OK);
    assert!(osd_shown(&d, "dnd off"), "{:?}", d.log());
}

/// With the default kinds and no `bluetooth` module, BlueZ is never read: not one call reaches it.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_kinds_off_read_no_bluez() {
    let (_bus, bluez, _sway, _hypr, d) = osd_passive_daemon("osd-no-bt", "[\"volume\", \"mic\", \"brightness\"]", FakeBluez::serve);
    bluez.set_powered(false);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(bluez.calls(), Vec::<String>::new(), "{:?}", d.log());
    assert_eq!(d.count("osd surface on"), 0, "{:?}", d.log());
}

/// With `kinds = ["volume"]`, a microphone mute flip shows nothing (the sound source still
/// publishes it: the volume kind brings the OSD's scope), and a volume change still shows.
#[test]
#[ignore = "headless sway (nix develop)"]
fn osd_the_volume_kind_alone_shows_no_microphone_pill() {
    let (sway, _hypr, d) = osd_daemon("osd-volume-only", 1, "kinds = [\"volume\"]\n", |_| ());
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SOURCE, 100, true));
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("osd surface on"), 0, "a mute flip without the mic kind: {:?}", d.log());
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 90, false));
    assert!(osd_shown(&d, "volume 90%"), "the volume kind still shows: {:?}", d.log());
}

/// `--osd brightness` with a backlight but without the `brightness` kind: exit 0, its fixed line,
/// no pill.
#[test]
#[ignore = "headless sway (nix develop)"]
fn osd_the_brightness_verb_without_its_kind_shows_nothing() {
    let (sway, _hypr, d) = osd_daemon("osd-bright-kind", 1, "kinds = [\"volume\", \"mic\"]\n", |sway| {
        fake_backlight(sway, "intel_backlight", 9696, 19393);
    });
    assert_eq!(osd_brightness(&sway), EXIT_OK);
    assert!(d.wait_for("osd: brightness asked, but brightness is not in osd.kinds", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("osd surface on"), 0, "{:?}", d.log());
}

/// The `bluetooth` module runs the BlueZ source anyway: with the default kinds, a power flip that
/// reaches the bar still shows no pill.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_a_bluetooth_flip_without_its_kind_shows_nothing() {
    let bus = PrivateBus::start("osd-bt-module");
    let bluez = FakeBluez::serve(&bus);
    let sway = Sway::start("osd-bt-module", 1);
    let _hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let toml = format!(
        "modules = [\"bluetooth\", \"osd\", \"clock\"]\n[osd]\nbacklight_dir = \"{}\"\n",
        sway.runtime.join("no-backlight").display()
    );
    let options =
        DaemonOptions { bar_toml: Some(&toml), system_bus: Some(&bus.address), pw_dump: PwDump::Fifo, ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500) + GRACE_OVER);
    assert!(!bluez.calls().is_empty(), "the bluetooth module reads BlueZ: {:?}", d.log());
    bluez.set_powered(false);
    thread::sleep(Duration::from_millis(800));
    assert_eq!(d.count("osd surface on"), 0, "bluetooth is not in the kinds: {:?}", d.log());
}

// ---- The OSD's layout and track kinds. ----

const OSD_LAYOUT_BAR: &str = "modules = [\"osd\"]\n[osd]\nkinds = [\"layout\"]\n";

/// Under Mango, the OSD alone with the `layout` kind (no keyboard module): the first snapshot's
/// layout is the baseline, the next snapshot's French layout shows the pill, and the log says the
/// layout changed, never its name. Then the same under Sway, the harness switching the layout on
/// its private socket.
#[test]
#[ignore = "headless sway (nix develop)"]
fn osd_a_layout_change_shows_the_pill() {
    let (sway, mango, d) = mango_keyboard_daemon("osd-layout-mango", OSD_LAYOUT_BAR);
    thread::sleep(GRACE_OVER);
    assert_eq!(d.count("osd surface on"), 0, "the first layout is the baseline: {:?}", d.log());
    mango.push_monitors("mango-monitors-layout-fr.json");
    assert!(osd_shown(&d, "layout changed"), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| osd_box(s).is_some()), "the pill drawn: {:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("French") || l.contains("English")), "{:?}", d.log());
    drop(d);
    drop(mango);
    drop(sway);

    let sway = Sway::start("osd-layout-sway", 1);
    let _keyboard = sway.keyboard();
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(OSD_LAYOUT_BAR), backend: Backend::Sway, ..DaemonOptions::default() });
    assert!(d.wait_for("compositor: Sway ($SWAYSOCK)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    // GET_INPUTS read (the baseline), then past its grace.
    thread::sleep(Duration::from_millis(500) + GRACE_OVER);
    assert_eq!(d.count("osd surface on"), 0, "the first layout is the baseline: {:?}", d.log());
    sway.command("input type:keyboard xkb_switch_layout next");
    assert!(osd_shown(&d, "layout changed"), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("French") || l.contains("English")), "{:?}", d.log());
}

/// The OSD alone with the `track` kind on a private session bus whose fake player plays "Harbor
/// Lights": a new title while playing shows the pill; a pause and a resume of that title show no
/// second one. No title reaches the log.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_a_track_change_while_playing_shows_the_pill() {
    let toml = "modules = [\"osd\", \"clock\"]\n[osd]\nkinds = [\"track\"]\n";
    let (_bus, _sway, _hypr, d, player) = media_daemon("osd-track", toml, None);
    assert!(d.wait_for("media: shown", DELAY), "the players are read for the kind: {:?}", d.log());
    thread::sleep(GRACE_OVER);
    assert_eq!(d.count("osd surface on"), 0, "the first track is the baseline: {:?}", d.log());
    player.set_track("Tidal Reach", "Wavecrest", 180_000_000);
    assert!(osd_shown(&d, "track changed"), "{:?}", d.log());
    assert!(d.wait_for("osd surface dropped (timeout", DELAY), "{:?}", d.log());
    player.set_status("Paused");
    thread::sleep(Duration::from_millis(300));
    player.set_status("Playing");
    thread::sleep(Duration::from_millis(800));
    assert_eq!(d.count("osd surface on"), 1, "a pause and a resume of the same title show nothing: {:?}", d.log());
    let titles = ["Harbor", "Tidal", "Wavecrest", "Tidewave"];
    assert!(!d.log().iter().any(|l| titles.iter().any(|t| l.contains(t))), "{:?}", d.log());
}

/// With the default kinds, a layout change under Mango and a new track on the session bus cost
/// nothing: the players are never read, no pill shows, and the loop does not wake in 5 s.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn osd_the_new_kinds_off_cost_no_wakeup() {
    let bus = PrivateBus::start("osd-kinds-off");
    let player = FakePlayer::start(&bus, PlayerSpec::playing("tidewave", "Harbor Lights"));
    let sway = Sway::start("osd-kinds-off", 1);
    let mango = FakeMango::start(&sway.runtime);
    let options = DaemonOptions {
        bar_toml: Some("modules = [\"osd\"]\n"),
        session_bus: Some(&bus.address),
        backend: Backend::Mango(&mango.socket),
        ..DaemonOptions::default()
    };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(wait_until(|| mango.requests() == ["watch all-clients", "watch all-monitors"]), "{:?}", mango.requests());
    // The default kinds hear the sound: its first dump is start-up work, and a slow runner reads it
    // after the loop looks quiet. Counted from there, it would pass for a layout's or a track's wake-up.
    assert!(d.wait_for("osd: sound baseline", DELAY), "{:?}", d.log());
    // The loop's clock turns each minute whatever the modules: the 5 s window ends before it.
    away_from_the_minute_until(50);
    let before = quiet_loop(&d);
    mango.push_monitors("mango-monitors-layout-fr-only.json");
    player.set_track("Tidal Reach", "Wavecrest", 180_000_000);
    thread::sleep(Duration::from_secs(5));
    assert_eq!(d.main_thread_wakeups().saturating_sub(before), 0, "a layout or a track change woke the loop: {:?}", d.log());
    assert_eq!(player.calls(), Vec::<String>::new(), "the players are never read: {:?}", d.log());
    assert_eq!(d.count("osd surface on"), 0, "{:?}", d.log());
}
