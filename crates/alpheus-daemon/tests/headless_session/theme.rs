//! The theme, style and mode files repainting the bar; the portal.

use super::*;

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn writing_theme_toml_repaints_the_bar_in_the_new_bar_bg() {
    let (sway, _hypr, mut d, config) = theme_bar("theme-reload");
    let (x, y) = BAR_BACKGROUND;
    // A rename into place (IN_MOVED_TO).
    write_atomically(&config, "theme.toml", "theme = \"tokyo-night\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: tokyo-night, dark", DELAY), "{:?}", d.log());
    let night = bar_bg("tokyo-night");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(night)), "{:?}", d.log());
    // A colour file the current theme does not read: same roles, no line, no repaint.
    let legacy = "bg = \"#102030\"\nfg = \"#e0e0e0\"\naccent = \"#ffaa00\"\nmuted = \"#808080\"\nsurface = \"#203040\"\nerror = \"#ff5555\"\nok = \"#55ff55\"\n";
    write_atomically(&config, "colors.toml", legacy);
    // A plain write (IN_CLOSE_WRITE).
    std::fs::write(config.join("theme.toml"), "theme = \"gruvbox\"\nmode = \"dark\"\n").unwrap();
    assert!(d.wait_for("theme reloaded: gruvbox, dark", DELAY), "{:?}", d.log());
    let gruvbox = bar_bg("gruvbox");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(gruvbox)), "{:?}", d.log());
    // theme.toml removed (IN_DELETE): no theme key and a colors.toml, so the wallpaper.
    std::fs::remove_file(config.join("theme.toml")).unwrap();
    assert!(d.wait_for("theme reloaded: wallpaper, dark", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some([0x10, 0x20, 0x30])), "{:?}", d.log());
    assert_eq!(d.count("theme reloaded:"), 3, "colors.toml under a preset changed nothing: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// End to end: a style set at startup reaches the painter, and the opaque region the
/// bar now sends is accepted (a bad one would end the client). Under underline the bar's last row is
/// the border line; above it, the margin stays on bar_bg.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_style_set_at_startup_is_painted() {
    let (sway, _hypr) = compositor("shapes-underline", 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"underline\"\n").unwrap();
    let mut d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let mocha = preset("catppuccin").unwrap().dark;
    let (line, bg) = (rgb(mocha.border_over(mocha.bar_bg)), rgb(mocha.bar_bg));
    let (x, y) = BAR_BACKGROUND;
    let bottom = 22 - 1; // bar.toml's default height, scale 1
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, bottom) == Some(line) && s.at(x, y) == Some(bg)), "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_module_colours_change_alone_repaints_the_bar() {
    let (_sway, _hypr, mut d, config) = theme_bar("theme-module-colors");
    // Same theme and mode, so the roles are equal: only the setting differs.
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"full\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, module colours full", DELAY), "{:?}", d.log());
    // The same text again: nothing changed, nothing repainted.
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"full\"\n");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("theme reloaded:"), 1, "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_burst_of_writes_repaints_once() {
    let (sway, _hypr, d, config) = theme_bar("theme-burst");
    for _ in 0..20 {
        write_atomically(&config, "theme.toml", "theme = \"nord\"\nmode = \"dark\"\n");
    }
    assert!(d.wait_for("theme reloaded: nord, dark", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    // The same text once more, well after the burst: the roles do not change, nothing is repainted.
    write_atomically(&config, "theme.toml", "theme = \"nord\"\nmode = \"dark\"\n");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("theme reloaded:"), 1, "one repaint for 21 writes: {:?}", d.log());
    let (x, y) = BAR_BACKGROUND;
    let nord = bar_bg("nord");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(nord)), "{:?}", d.log());
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn an_open_launcher_box_is_repainted_too() {
    let (sway, _hypr, d, config) = theme_bar("theme-launcher");
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // The box is centred: the output's middle column crosses it.
    let (old, new) = (popup_bg("catppuccin"), popup_bg("gruvbox"));
    assert_ne!(old, new);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| column(s, s.width / 2).contains(&old)), "the box on Base: {:?}", d.log());
    write_atomically(&config, "theme.toml", "theme = \"gruvbox\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: gruvbox, dark", DELAY), "{:?}", d.log());
    let repainted = |s: &Ppm| {
        let c = column(s, s.width / 2);
        c.contains(&new) && !c.contains(&old)
    };
    assert!(sway.wait_for_screen("HEADLESS-1", repainted), "the open box repainted on gruvbox's popup_bg: {:?}", d.log());
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn an_open_calendar_is_repainted_too() {
    let (sway, _hypr, d, config) = theme_bar("theme-calendar");
    sway.click(CLOCK_AT.0, CLOCK_AT.1, "button1");
    assert!(d.wait_for("calendar shown", DELAY), "{:?}", d.log());
    let (old, new) = (popup_bg("catppuccin"), popup_bg("gruvbox"));
    assert_ne!(old, new);
    let x = CLOCK_AT.0;
    assert!(sway.wait_for_screen("HEADLESS-1", |s| column(s, x).contains(&old)), "the calendar on Base: {:?}", d.log());
    write_atomically(&config, "theme.toml", "theme = \"gruvbox\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: gruvbox, dark", DELAY), "{:?}", d.log());
    let repainted = |s: &Ppm| {
        let c = column(s, x);
        c.contains(&new) && !c.contains(&old)
    };
    assert!(sway.wait_for_screen("HEADLESS-1", repainted), "the open calendar repainted: {:?}", d.log());
}

/// A colour file caught mid-write (matugen). A truncated
/// colors.toml keeps the colours on screen (one line, no flash of the default theme); the full
/// file then repaints once, in its own colours.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_truncated_colour_file_keeps_the_colours_until_the_full_one() {
    let (sway, _hypr, d, config) = theme_bar("theme-truncated");
    let (x, y) = BAR_BACKGROUND;
    // Legacy 7-key files: in dark mode, bar_bg is the file's bg.
    let first = "bg = \"#102030\"\nfg = \"#e0e0e0\"\naccent = \"#ffaa00\"\nmuted = \"#808080\"\nsurface = \"#203040\"\nerror = \"#ff5555\"\nok = \"#55ff55\"\n";
    let second = first.replace("#102030", "#304050");
    write_atomically(&config, "colors.toml", first);
    write_atomically(&config, "theme.toml", "theme = \"wallpaper\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: wallpaper, dark", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some([0x10, 0x20, 0x30])), "{:?}", d.log());
    let reloads = d.count("theme reloaded:");
    // A plain write cut mid-way (`fg = ` and nothing after): what a reader can catch of matugen's in-place write.
    std::fs::write(config.join("colors.toml"), &second[..20]).unwrap();
    assert!(d.wait_for("theme: keeping the current colours until the colour file is usable", DELAY), "{:?}", d.log());
    let mocha = bar_bg("catppuccin");
    assert_ne!(mocha, [0x10, 0x20, 0x30], "the flash check bites only if the two differ");
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(500) {
        let s = sway.screenshot("HEADLESS-1").expect("grim reads the output");
        assert_eq!(s.at(x, y), Some([0x10, 0x20, 0x30]), "kept, never the default theme's {mocha:?}: {:?}", d.log());
    }
    std::fs::write(config.join("colors.toml"), &second).unwrap();
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some([0x30, 0x40, 0x50])), "{:?}", d.log());
    assert_eq!(d.count("theme reloaded:"), reloads + 1, "one repaint for the truncated-then-full pair: {:?}", d.log());
    assert_eq!(d.count("invalid colors.toml"), 1, "the bad file logged once: {:?}", d.log());
    assert_eq!(d.count("keeping the current colours"), 1, "{:?}", d.log());
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn islands_gaps_show_what_is_behind_the_bar_and_translucent_blends_it() {
    let (sway, _hypr, d, config, behind) = shape_bar("shape-islands");
    let mocha = bar_bg("catppuccin");
    let pill = rgb(preset("catppuccin").unwrap().dark.pill_bg);
    assert_ne!(behind, pill, "the block check bites only if the background differs from pill_bg");
    let end = |s: &Ppm| s.at(s.width - 20, MIDDLE);
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"islands\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style islands", DELAY), "{:?}", d.log());
    // The empty right end is a gap: transparent. The clock's block is drawn on pill_bg: a bar that
    // drew nothing at all would show the background at the end too.
    let islands = |s: &Ppm| end(s) == Some(behind) && (0..s.width / 2).any(|x| s.at(x, MIDDLE) == Some(pill));
    assert!(sway.wait_for_screen("HEADLESS-1", islands), "{:?}", d.log());
    // Translucent (now ghost, the old name still parses) at 0.5: bar_bg premultiplied by the veil,
    // 0.5 × opacity = 64/255, over what is behind.
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"translucent\"\nopacity = 0.5\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style ghost, opacity 0.5", DELAY), "{:?}", d.log());
    let blend = |c: usize| {
        let a = 64.0 / 255.0;
        f32::from(mocha[c]) * a + f32::from(behind[c]) * (1.0 - a)
    };
    assert!((0..3).any(|c| (blend(c) - f32::from(mocha[c])).abs() > 2.0), "the blend check bites only if it differs from opaque");
    let blended = |s: &Ppm| end(s).is_some_and(|p| (0..3).all(|c| (f32::from(p[c]) - blend(c)).abs() <= 2.0));
    assert!(sway.wait_for_screen("HEADLESS-1", blended), "{:?}", d.log());
    // Back to flat: opaque again, end to end.
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"flat\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style flat", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| end(s) == Some(mocha)), "{:?}", d.log());
    assert_eq!(d.count("theme reloaded:"), 3, "one reload per write: {:?}", d.log());
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn floating_moves_the_bar_down_by_its_margin_and_back() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-floating");
    let mocha = bar_bg("catppuccin");
    // The middle column crosses the bar's empty middle (the clock sits at the left edge).
    let first_row = |s: &Ppm| (0..s.height).find(|y| s.at(s.width / 2, *y) == Some(mocha));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| first_row(s) == Some(0)), "flat: from the top edge: {:?}", d.log());
    assert!(wait_until(|| sway.workspace_y() == Some(22)), "flat reserves the bar's height: {:?}", sway.workspace_y());
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"floating\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style floating", DELAY), "{:?}", d.log());
    // 6 px lower, the margin above showing what is behind, the top-left corner rounded off. A bar
    // that never repainted after its new configure would still show its old flat buffer at (6, 6).
    let floating = |s: &Ppm| first_row(s) == Some(6) && (0..6).all(|y| s.at(s.width / 2, y) == Some(behind)) && s.at(6, 6) == Some(behind);
    assert!(sway.wait_for_screen("HEADLESS-1", floating), "{:?}", d.log());
    // The exclusive zone is the bar height and the compositor adds the 6 px
    // top margin, so tiled windows start at 6 + 22, just under the floating bar.
    assert!(wait_until(|| sway.workspace_y() == Some(28)), "floating: windows start at 6 + 22: {:?}", sway.workspace_y());
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"flat\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style flat", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| first_row(s) == Some(0) && s.at(6, 6) == Some(mocha)), "{:?}", d.log());
    assert!(wait_until(|| sway.workspace_y() == Some(22)), "back to 22: {:?}", sway.workspace_y());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// The calendar hangs from the bar's surface; a switch to floating moves and resizes
/// that surface, so the calendar is closed first, and opens again on the moved bar.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_switch_to_floating_closes_a_popup_hanging_from_the_bar() {
    let (sway, _hypr, mut d, config, _behind) = shape_bar("shape-popup");
    let (x, y) = CLOCK_AT;
    sway.click(x, y, "button1");
    assert!(d.wait_for("calendar shown", DELAY), "{:?}", d.log());
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"floating\"\n");
    assert!(d.wait_for("popup closed (restyled)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style floating", DELAY), "{:?}", d.log());
    // The reload's line names the change, then the restyle closes the popup, before the bar moves.
    let log = d.log();
    let reload = log.iter().position(|l| l.contains("theme reloaded:"));
    let popup = log.iter().position(|l| l.contains("popup closed (restyled)"));
    assert!(matches!((reload, popup), (Some(r), Some(p)) if r < p), "the reload line, then the close: {log:?}");
    // The moved bar, painted at its new place (its first row 6 px down): the clock is 6 px further
    // right and down.
    let mocha = bar_bg("catppuccin");
    let first_row = |s: &Ppm| (0..s.height).find(|y| s.at(s.width / 2, *y) == Some(mocha));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| first_row(s) == Some(6)), "{:?}", d.log());
    sway.click(x + 6, y + 6, "button1");
    assert!(d.wait_for_count("calendar shown", 2, DELAY), "the calendar opens again on the moved bar: {:?}", d.log());
    // A style switch that keeps the placement leaves an open popup alone.
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"floating\"\nmodule_colors = \"full\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, module colours full", DELAY), "{:?}", d.log());
    assert_eq!(d.count("popup closed"), 1, "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// An invalid style is one warning and `flat`, with one repaint; reading the same
/// file again repeats neither the warning nor the reload.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn an_invalid_style_warns_once_and_falls_back_to_flat() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-invalid");
    let mocha = bar_bg("catppuccin");
    let end = |s: &Ppm| s.at(s.width - 20, MIDDLE);
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"islands\"\n");
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style islands", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| end(s) == Some(behind)), "{:?}", d.log());
    let bad = "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"round\"\n";
    write_atomically(&config, "theme.toml", bad);
    assert!(d.wait_for("style must be one of", DELAY), "{:?}", d.log());
    assert!(d.wait_for("theme reloaded: catppuccin, dark, style flat", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| end(s) == Some(mocha)), "flat again: {:?}", d.log());
    // The same file again, then with a comment: two more reads, nothing new to say.
    write_atomically(&config, "theme.toml", bad);
    write_atomically(&config, "theme.toml", &format!("# still round\n{bad}"));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("style must be one of"), 1, "the warning is not repeated: {:?}", d.log());
    assert_eq!(d.count("theme reloaded:"), 2, "islands, then flat once: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// The mode file the TUI reads, or None.
fn mode_file(sway: &Sway) -> Option<String> {
    std::fs::read_to_string(sway.runtime.join("alpheus/mode")).ok()
}

/// Polls the mode file until it holds `text`, 10 s at most.
fn wait_for_mode_file(sway: &Sway, text: &str) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if mode_file(sway).as_deref() == Some(text) {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn mode_auto_follows_the_portal_without_the_tray() {
    let bus = PrivateBus::start("appearance-auto");
    let portal = FakePortal::start(&bus, 1);
    let (sway, _hypr) = compositor("appearance-auto", 1);
    // No theme.toml: mode "auto" is the default.
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("appearance: the portal says dark", DELAY), "{:?}", d.log());
    portal.set(2);
    assert!(d.wait_for("appearance: the portal says light", DELAY), "{:?}", d.log());
    assert_eq!(d.count("appearance:"), 2, "one line per change: {:?}", d.log());
    assert_eq!(d.count("tray:"), 0, "the tray module is off: {:?}", d.log());
    assert_eq!(portal.calls().len(), 1, "one ReadOne: {:?}", portal.calls());
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_fixed_mode_without_the_tray_never_opens_the_session_bus() {
    let bus = PrivateBus::start("appearance-fixed");
    let portal = FakePortal::start(&bus, 2);
    let (sway, _hypr) = compositor("appearance-fixed", 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(portal.calls(), Vec::<String>::new(), "never asked");
    assert_eq!(d.count("appearance:"), 0, "{:?}", d.log());
}

/// The bar turns light (pixel-checked) and the mode file follows. The switch from mode = "dark" to
/// "auto" in theme.toml starts the portal at once: `follow_portal_if_auto` runs after the new
/// settings are stored.
#[test]
#[ignore = "headless sway, grim and dbus-daemon (nix develop)"]
fn switching_to_auto_turns_the_bar_light_and_the_mode_file_follows() {
    let bus = PrivateBus::start("appearance-light");
    let portal = FakePortal::start(&bus, 2);
    let (sway, _hypr) = compositor("appearance-light", 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let (x, y) = BAR_BACKGROUND;
    let (dark, light) = (bar_bg("catppuccin"), rgb(preset("catppuccin").unwrap().light.unwrap().bar_bg));
    assert_ne!(dark, light, "the pixel check bites only if the two differ");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(dark)), "{:?}", d.log());
    assert!(wait_for_mode_file(&sway, "dark\n"), "{:?}", mode_file(&sway));
    assert_eq!(portal.calls().len(), 0, "a fixed mode never asks");
    write_atomically(&config, "theme.toml", "theme = \"catppuccin\"\nmode = \"auto\"\n");
    assert!(d.wait_for("appearance: the portal says light", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(light)), "the bar on Latte's bar_bg: {:?}", d.log());
    assert!(wait_for_mode_file(&sway, "light\n"), "{:?}", mode_file(&sway));
    let perms = std::fs::metadata(sway.runtime.join("alpheus")).unwrap().permissions().mode() & 0o777;
    assert_eq!(perms, 0o700, "owner-only");
}

/// An empty theme.toml left on purpose means the defaults: at startup with no line about it, and on
/// a reload the colour files are still read, so matugen's next wallpaper repaints the bar.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn an_empty_theme_toml_repaints_on_a_new_wallpaper() {
    let (sway, _hypr) = compositor("theme-blank-wallpaper", 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "").unwrap();
    std::fs::write(config.join("colors.toml"), wallpaper("#102030")).unwrap();
    let mut d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let (x, y) = BAR_BACKGROUND;
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some([0x10, 0x20, 0x30])), "{:?}", d.log());
    write_atomically(&config, "colors.toml", &wallpaper("#405060"));
    assert!(d.wait_for("theme reloaded: wallpaper, dark", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some([0x40, 0x50, 0x60])), "{:?}", d.log());
    assert_eq!(d.count("theme.toml is empty"), 0, "an empty file is the defaults, no fault: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// An editor truncating theme.toml mid-save: the islands bar stays islands (never flat and back),
/// one line says so, and a new wallpaper written meanwhile still repaints it.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_truncated_theme_toml_keeps_the_style_and_still_reads_a_new_wallpaper() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-truncated");
    let end = |s: &Ppm| s.at(s.width - 20, MIDDLE);
    std::fs::write(config.join("colors.toml"), wallpaper("#102030")).unwrap();
    write_atomically(&config, "theme.toml", "theme = \"wallpaper\"\nmode = \"dark\"\nstyle = \"islands\"\n");
    assert!(d.wait_for("theme reloaded: wallpaper, dark, style islands", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| end(s) == Some(behind)), "{:?}", d.log());
    std::fs::write(config.join("theme.toml"), "").unwrap();
    assert!(d.wait_for("theme.toml is empty", DELAY), "{:?}", d.log());
    write_atomically(&config, "colors.toml", &wallpaper("#405060"));
    assert!(d.wait_for_count("theme reloaded:", 2, DELAY), "{:?}", d.log());
    assert!(d.log().iter().any(|l| l.ends_with("theme reloaded: wallpaper, dark")), "the colours alone: {:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| end(s) == Some(behind)), "still islands: {:?}", d.log());
    assert_eq!(d.count("theme.toml is empty"), 1, "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// An empty theme.toml is mode auto: the portal's switch to light repaints the bar and rewrites the
/// mode file the TUI reads.
#[test]
#[ignore = "headless sway, grim and dbus-daemon (nix develop)"]
fn an_empty_theme_toml_follows_the_portal_and_the_mode_file_too() {
    let bus = PrivateBus::start("appearance-blank");
    let portal = FakePortal::start(&bus, 1);
    let (sway, _hypr) = compositor("appearance-blank", 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "").unwrap();
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("appearance: the portal says dark", DELAY), "{:?}", d.log());
    let (x, y) = BAR_BACKGROUND;
    let (dark, light) = (bar_bg("catppuccin"), rgb(preset("catppuccin").unwrap().light.unwrap().bar_bg));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(dark)), "{:?}", d.log());
    assert!(wait_for_mode_file(&sway, "dark\n"), "{:?}", mode_file(&sway));
    portal.set(2);
    assert!(d.wait_for("appearance: the portal says light", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(light)), "{:?}", d.log());
    assert!(wait_for_mode_file(&sway, "light\n"), "{:?}", mode_file(&sway));
    assert_eq!(d.count("theme.toml is empty"), 0, "{:?}", d.log());
}

/// A portal answering late never blocks the bar. A dark first frame (and a dark mode file, written
/// at startup), then light when the answer comes after 1 s.
#[test]
#[ignore = "headless sway, grim and dbus-daemon (nix develop)"]
fn a_late_portal_paints_dark_first_then_light() {
    let bus = PrivateBus::start("appearance-late");
    let _portal = FakePortal::start_late(&bus, 2, Duration::from_secs(1));
    let (sway, _hypr) = compositor("appearance-late", 1);
    // No theme.toml: catppuccin, mode "auto".
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), session_bus: Some(&bus.address), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let (x, y) = BAR_BACKGROUND;
    let (dark, light) = (bar_bg("catppuccin"), rgb(preset("catppuccin").unwrap().light.unwrap().bar_bg));
    assert!(wait_for_mode_file(&sway, "dark\n"), "written at startup, before the answer: {:?}", mode_file(&sway));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(dark)), "{:?}", d.log());
    assert_eq!(d.count("appearance: the portal says light"), 0, "the dark frame came before the answer: {:?}", d.log());
    assert!(d.wait_for("appearance: the portal says light", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(x, y) == Some(light)), "{:?}", d.log());
    assert!(wait_for_mode_file(&sway, "light\n"), "{:?}", mode_file(&sway));
    assert_eq!(d.count("appearance: no portal"), 0, "1 s is within the 2 s deadline: {:?}", d.log());
}
