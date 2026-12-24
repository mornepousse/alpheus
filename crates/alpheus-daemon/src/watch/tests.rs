use super::*;
use alpheus_base::sys::inotify::event::Event;
use alpheus_base::sys::inotify::events::HEADER;
use alpheus_common::theme::settings::THEME_FILE;

#[test]
fn a_reload_repaints_when_only_the_module_colours_changed() {
    let r = Roles::default();
    assert!(!repaint_needed(&r, &r, false), "nothing changed: no repaint");
    assert!(repaint_needed(&r, &r, true), "equal roles, other module colours: repaint");
    let other = Roles { fg: alpheus_common::theme::Rgb(1, 2, 3), ..Roles::default() };
    assert!(repaint_needed(&other, &r, false), "other roles: repaint");
    assert_eq!(
        [ModuleColors::None, ModuleColors::Icons, ModuleColors::Full, ModuleColors::Pills].map(colours_name),
        ["none", "icons", "full", "pills"]
    );
}

use alpheus_common::theme::settings::{BarStyle, ThemeSettings};

fn shaped(style: BarStyle, opacity: f32, module_colors: ModuleColors) -> ThemeSettings {
    ThemeSettings { style, opacity, module_colors, ..ThemeSettings::default() }
}

#[test]
fn a_reload_restyles_on_a_new_style_opacity_or_module_colours() {
    let flat = shaped(BarStyle::Flat, 0.8, ModuleColors::Icons);
    let same = shape_change(&flat, &flat.clone());
    assert_eq!((same.repaint, same.placement, same.note.as_str()), (false, false, ""), "nothing changed");
    let c = shape_change(&flat, &shaped(BarStyle::Islands, 0.8, ModuleColors::Icons));
    assert_eq!((c.repaint, c.placement, c.note.as_str()), (true, false, ", style islands"));
    let c = shape_change(&flat, &shaped(BarStyle::Flat, 0.8, ModuleColors::Pills));
    assert_eq!((c.repaint, c.placement, c.note.as_str()), (true, false, ", module colours pills"));
    let ghost = shaped(BarStyle::Ghost, 0.8, ModuleColors::Icons);
    let c = shape_change(&ghost, &shaped(BarStyle::Ghost, 0.5, ModuleColors::Icons));
    assert_eq!((c.repaint, c.placement, c.note.as_str()), (true, false, ", opacity 0.5"));
    let c = shape_change(&flat, &shaped(BarStyle::Flat, 0.5, ModuleColors::Icons));
    assert_eq!((c.repaint, c.note.as_str()), (false, ""), "outside ghost the opacity changes no pixel");
    let c = shape_change(&flat, &shaped(BarStyle::Ghost, 0.5, ModuleColors::Full));
    assert_eq!(c.note, ", module colours full, style ghost, opacity 0.5", "every change, in a fixed order");
}

#[test]
fn only_a_switch_to_or_from_a_floating_placement_reconfigures_the_surfaces() {
    use BarStyle::*;
    let s = |style| shaped(style, 0.8, ModuleColors::Icons);
    assert!(shape_change(&s(Flat), &s(Floating)).placement, "flat -> floating");
    assert!(shape_change(&s(Floating), &s(Islands)).placement, "floating -> islands");
    for (a, b) in [(Flat, Islands), (Islands, Powerline), (Floating, Floating), (Floating, Ghost), (Gradient, Stripe)] {
        assert!(!shape_change(&s(a), &s(b)).placement, "{a:?} -> {b:?} keeps the placement");
    }
    // Ghost floats, and raised's surface is taller by its deeper shadow.
    for (a, b) in [(Underline, Ghost), (Ghost, Flat), (Floating, Raised), (Raised, Fade)] {
        assert!(shape_change(&s(a), &s(b)).placement, "{a:?} -> {b:?} changes the placement");
    }
}

/// An editor that truncates theme.toml before writing it hands a reload an empty file: the
/// settings in effect stay (a floating bar never flips to flat and back, closing a popup), and
/// the next real file applies. A missing theme.toml is not empty: its defaults apply.
#[test]
fn an_empty_theme_toml_during_a_reload_keeps_the_settings() {
    let dir = temp("blank");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(THEME_FILE);
    let floating = ThemeSettings { style: BarStyle::Floating, ..ThemeSettings::default() };
    for blank in ["", " \n\t\n"] {
        std::fs::write(&path, blank).unwrap();
        let r = reload_settings(&dir, &ThemeSaved::default(), &floating, || None);
        assert_eq!((r.settings.style, r.kept), (BarStyle::Floating, true), "{blank:?}: kept");
    }
    std::fs::write(&path, "style = \"islands\"\n").unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &floating, || None);
    assert_eq!((r.settings.style, r.kept), (BarStyle::Islands, false), "a real file applies");
    std::fs::remove_file(&path).unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &floating, || None);
    assert_eq!((r.settings.style, r.kept), (BarStyle::Flat, false), "no file: the defaults apply");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An empty theme.toml keeps the settings in effect, but a key saved from the control center still
/// applies over them.
#[test]
fn a_saved_key_applies_while_theme_toml_is_empty() {
    let dir = temp("blank-saved");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    let floating = ThemeSettings { style: BarStyle::Floating, ..ThemeSettings::default() };
    let saved = ThemeSaved::from_table("opacity = 0.5\n".parse().unwrap());
    let r = reload_settings(&dir, &saved, &floating, || None);
    assert_eq!((r.settings.opacity, r.settings.style), (0.5, BarStyle::Floating), "the saved key lands, the style stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A wallpaper colour file of the 16 roles whose `bar_bg` is `bg`.
fn colours(bg: &str) -> String {
    let rest = [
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
    for (name, colour) in rest {
        text.push_str(&format!("{name} = \"{colour}\"\n"));
    }
    text
}

/// An empty theme.toml left on purpose (the defaults) keeps only the settings: the colour files
/// are read again (matugen's next wallpaper repaints), and nothing worth a line is kept when the
/// settings in effect are what an empty file means (startup's catch-up resolve logs nothing).
#[test]
fn an_empty_theme_toml_still_reads_the_colour_files() {
    let dir = temp("blank-colours");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    std::fs::write(dir.join(DARK_FILE), colours("#102030")).unwrap();
    // What startup resolved: an empty file with a colors.toml is the wallpaper.
    let (startup, _) = resolve_dir(&dir, &ThemeSaved::default(), || None);
    let r = reload_settings(&dir, &ThemeSaved::default(), &startup, || None);
    assert_eq!(r.resolved.roles.bar_bg, alpheus_common::theme::Rgb(0x10, 0x20, 0x30));
    assert!(!r.kept, "the settings in effect are the empty file's: nothing to say");
    std::fs::write(dir.join(DARK_FILE), colours("#405060")).unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &startup, || None);
    assert_eq!(r.resolved.roles.bar_bg, alpheus_common::theme::Rgb(0x40, 0x50, 0x60), "the new wallpaper");
    assert_eq!(r.settings, startup);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A hand edit of theme.toml (or its truncation mid-save) never lifts the saved values: they are
/// laid over what the file says at every reload, as at start.
#[test]
fn a_hand_edit_of_theme_toml_keeps_the_saved_values_on_top() {
    let dir = temp("saved-on-top");
    std::fs::create_dir_all(&dir).unwrap();
    let saved = ThemeSaved::from_table("mode = \"light\"\nopacity = 0.5\n".parse().unwrap());
    std::fs::write(dir.join(THEME_FILE), "mode = \"dark\"\nstyle = \"islands\"\n").unwrap();
    let (startup, _) = resolve_dir(&dir, &saved, || None);
    assert_eq!((startup.mode, startup.opacity), (ModeSetting::Light, 0.5));
    std::fs::write(dir.join(THEME_FILE), "mode = \"dark\"\nstyle = \"powerline\"\nopacity = 0.9\n").unwrap();
    let r = reload_settings(&dir, &saved, &startup, || None);
    assert_eq!((r.settings.mode, r.settings.opacity), (ModeSetting::Light, 0.5), "the saved values stay on top");
    assert_eq!(r.settings.style.name(), "powerline", "the file's other keys follow its edit");
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    let r = reload_settings(&dir, &saved, &r.settings, || None);
    assert_eq!(r.settings.mode, ModeSetting::Light, "an emptied file keeps the settings in effect, the saved ones with them");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A refused colour file (the 7-key form of 0.4.5 and before) is warned of once at the start; the
/// reload that follows sees the same line and logs nothing (`theme_changed` logs `fresh` lines only).
#[test]
fn a_refused_colour_file_warns_at_start_and_not_on_a_reload() {
    let dir = temp("refused-reload");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "theme = \"wallpaper\"\n").unwrap();
    std::fs::write(
        dir.join(DARK_FILE),
        "bg = \"#102030\"\nfg = \"#e0e0e0\"\naccent = \"#ffaa00\"\nmuted = \"#808080\"\nsurface = \"#203040\"\nerror = \"#ff5555\"\nok = \"#55ff55\"\n",
    )
    .unwrap();
    let (startup, resolved) = resolve_dir(&dir, &ThemeSaved::default(), || None);
    let at_start = resolved.lines();
    assert!(at_start.len() == 1 && at_start[0].contains("missing role"), "one line at the start: {at_start:?}");
    let r = reload_settings(&dir, &ThemeSaved::default(), &startup, || None);
    let now = r.resolved.lines();
    assert_eq!(fresh(&at_start, &now).count(), 0, "the reload logs nothing new: {now:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The portal's word still applies under an empty theme.toml in mode auto (its default).
#[test]
fn an_empty_theme_toml_still_follows_the_portal() {
    use alpheus_common::theme::presets::preset;
    let dir = temp("blank-portal");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(THEME_FILE), "").unwrap();
    let auto = ThemeSettings::default();
    let catppuccin = preset("catppuccin").unwrap();
    let r = reload_settings(&dir, &ThemeSaved::default(), &auto, || Some(Mode::Light));
    assert_eq!(r.resolved.roles, catppuccin.light.unwrap(), "light");
    let r = reload_settings(&dir, &ThemeSaved::default(), &auto, || Some(Mode::Dark));
    assert_eq!(r.resolved.roles, catppuccin.dark, "dark");
    let dark = ThemeSettings { mode: ModeSetting::Dark, ..auto };
    let r = reload_settings(&dir, &ThemeSaved::default(), &dark, || panic!("a fixed mode never asks"));
    assert_eq!(r.resolved.roles, catppuccin.dark);
    let _ = std::fs::remove_dir_all(&dir);
}

fn no_link(_: &[u8]) -> bool {
    false
}

fn all_links(_: &[u8]) -> bool {
    true
}

/// One raw record as the kernel lays it out: the name NUL-padded to a multiple of 16.
fn record(wd: i32, mask: u32, name: &str) -> Vec<u8> {
    let len = if name.is_empty() { 0 } else { (name.len() / 16 + 1) * 16 };
    let mut r = Vec::new();
    r.extend_from_slice(&wd.to_ne_bytes());
    r.extend_from_slice(&mask.to_ne_bytes());
    r.extend_from_slice(&0u32.to_ne_bytes());
    r.extend_from_slice(&(len as u32).to_ne_bytes());
    r.extend_from_slice(name.as_bytes());
    r.resize(HEADER + len, 0);
    r
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-watch-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn records_are_parsed_and_a_truncated_tail_dropped() {
    let mut buf = record(1, libc::IN_CLOSE_WRITE, "theme.toml");
    buf.extend(record(1, libc::IN_DELETE_SELF, ""));
    buf.extend(&record(1, libc::IN_CREATE, "colors.toml")[..20]);
    let events: Vec<Event> = Events(&buf).collect();
    assert_eq!(
        events,
        [
            Event { wd: 1, mask: libc::IN_CLOSE_WRITE, name: &b"theme.toml"[..] },
            Event { wd: 1, mask: libc::IN_DELETE_SELF, name: &b""[..] }
        ]
    );
    assert_eq!(Events(&[0u8; 7]).count(), 0, "shorter than a header: nothing, no panic");
}

#[test]
fn only_the_three_theme_files_count() {
    for f in THEME_FILES {
        for mask in [libc::IN_CLOSE_WRITE, libc::IN_MOVED_TO, libc::IN_DELETE] {
            assert!(touches_theme(mask, f.as_bytes(), &no_link), "{f} {mask:#x}");
        }
    }
    for other in ["bar.toml", "launcher.toml", "theme.toml.tmp", "colors.toml~", ".theme.toml.swp", ""] {
        assert!(!touches_theme(libc::IN_CLOSE_WRITE, other.as_bytes(), &all_links), "{other}");
    }
    assert!(!touches_theme(libc::IN_CREATE | libc::IN_ISDIR, b"theme.toml", &all_links), "a directory by that name");
}

#[test]
fn a_new_regular_file_waits_for_its_close_write_but_a_new_link_counts() {
    assert!(!touches_theme(libc::IN_CREATE, b"theme.toml", &no_link), "still empty: its IN_CLOSE_WRITE follows");
    assert!(touches_theme(libc::IN_CREATE, b"theme.toml", &all_links), "ln -sf, home-manager: no IN_CLOSE_WRITE ever comes");
}

#[test]
fn a_burst_folds_into_one_batch() {
    let mut buf = Vec::new();
    for i in 0..20 {
        buf.extend(record(3, libc::IN_CLOSE_WRITE, THEME_FILES[i % 3]));
        buf.extend(record(3, libc::IN_CLOSE_WRITE, "bar.toml"));
    }
    assert_eq!(scan(&buf, Some((On::Dir(3), b"alpheus")), None, &no_link), Batch { theme: true, ..Batch::default() });
    let unrelated: Vec<u8> = (0..20).flat_map(|_| record(3, libc::IN_CLOSE_WRITE, "launcher.toml")).collect();
    assert_eq!(scan(&unrelated, Some((On::Dir(3), b"alpheus")), None, &no_link), Batch::default());
    let other_watch = record(9, libc::IN_CLOSE_WRITE, "theme.toml");
    assert_eq!(scan(&other_watch, Some((On::Dir(3), b"alpheus")), None, &no_link), Batch::default(), "another watch's record");
    assert!(scan(&record(-1, libc::IN_Q_OVERFLOW, ""), Some((On::Dir(3), b"alpheus")), None, &no_link).theme, "records lost: re-read");
}

#[test]
fn the_directory_appearing_or_going_rearms() {
    let p = On::Parent(2);
    let both = Batch { theme: true, rearm: true, ..Batch::default() };
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "alpheus"), Some((p, b"alpheus")), None, &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_MOVED_TO | libc::IN_ISDIR, "alpheus"), Some((p, b"alpheus")), None, &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "other"), Some((p, b"alpheus")), None, &no_link), Batch::default());
    assert_eq!(
        scan(&record(2, libc::IN_CREATE, "alpheus"), Some((p, b"alpheus")), None, &no_link),
        Batch::default(),
        "a file named alpheus"
    );
    for gone in [libc::IN_DELETE_SELF, libc::IN_MOVE_SELF, libc::IN_IGNORED] {
        assert_eq!(scan(&record(4, gone, ""), Some((On::Dir(4), b"alpheus")), None, &no_link), both, "{gone:#x}");
    }
}

#[test]
fn a_reload_logs_only_new_warnings() {
    let before = vec!["a".to_string(), "b".to_string()];
    let now = vec!["b".to_string(), "c".to_string()];
    assert_eq!(fresh(&before, &now).collect::<Vec<_>>(), [&"c".to_string()]);
    assert_eq!(fresh(&now, &now).count(), 0, "the same warnings again: nothing");
}

/// The kernel merges identical successive records, so the burst alternates the three files:
/// 200 records of 32 bytes, more than one 4 KB read.
#[test]
fn a_burst_bigger_than_one_read_drains_in_one_call() {
    let d = temp("burst");
    std::fs::create_dir_all(&d).unwrap();
    let mut w = Watches::start(&d, None).unwrap();
    assert!(matches!(w.theme_on(), On::Dir(_)), "{:?}", w.theme_on());
    assert_eq!(w.drain(), Batch::default(), "nothing yet");
    for i in 0..200 {
        std::fs::write(d.join(THEME_FILES[i % 3]), format!("# {i}\n")).unwrap();
    }
    assert!(w.drain().theme, "the burst seen");
    assert_eq!(w.drain(), Batch::default(), "wholly drained: nothing left for a second dispatch");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_directory_is_awaited_in_its_parent_and_followed_when_it_goes() {
    let parent = temp("parent");
    std::fs::create_dir_all(&parent).unwrap();
    let d = parent.join("alpheus");
    let mut w = Watches::start(&d, None).unwrap();
    assert!(matches!(w.theme_on(), On::Parent(_)), "{:?}", w.theme_on());
    std::fs::create_dir(parent.join("other")).unwrap();
    assert_eq!(w.drain(), Batch::default(), "another directory: nothing");
    std::fs::create_dir(&d).unwrap();
    assert_eq!(w.drain(), Batch { theme: true, rearm: true, ..Batch::default() }, "it appeared");
    assert!(matches!(w.theme_on(), On::Dir(_)), "{:?}", w.theme_on());
    std::fs::write(d.join("theme.toml.tmp"), "theme = \"nord\"\n").unwrap();
    std::fs::rename(d.join("theme.toml.tmp"), d.join(THEME_FILE)).unwrap();
    assert!(w.drain().theme, "renamed into place");
    std::fs::remove_file(d.join(THEME_FILE)).unwrap();
    std::fs::remove_dir(&d).unwrap();
    assert_eq!(w.drain(), Batch { theme: true, rearm: true, ..Batch::default() }, "it went");
    assert!(matches!(w.theme_on(), On::Parent(_)), "back to waiting in the parent: {:?}", w.theme_on());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn an_unwatchable_directory_is_one_line_never_a_panic() {
    let w = Watches::start(Path::new("/nonexistent-alpheus-parent/alpheus"), None).unwrap();
    assert!(!w.theme_armed(), "neither the directory nor its parent exists: no theme target, no panic");
    assert!(!w.shield_armed());
    assert!(
        arm(&Inotify::new().unwrap(), Path::new("/nonexistent-alpheus-parent/alpheus"), DIR_MASK, None).unwrap_err().reason == "not found"
    );
}

/// A directory created between the failed `add` and the parent's arm is found by
/// the retry (its creation would otherwise never be reported by anyone).
#[test]
fn a_directory_created_while_the_parent_is_armed_is_found() {
    let parent = temp("arm-race");
    std::fs::create_dir_all(&parent).unwrap();
    let dir = parent.join("late");
    let fd = Inotify::new().unwrap();
    let on = arm_with(&fd, &dir, DIR_MASK, None, || std::fs::create_dir(&dir).unwrap()).unwrap();
    assert!(matches!(on, On::Dir(_)), "the directory, not its parent: {on:?}");
    // Control: with nothing created in between, the parent waits.
    let other = parent.join("never");
    assert!(matches!(arm_with(&fd, &other, DIR_MASK, None, || {}).unwrap(), On::Parent(_)));
    let _ = std::fs::remove_dir_all(&parent);
}

/// The parent's stray watch is dropped once the retry found the directory, unless the descriptor is
/// another target's (inotify gives one per inode).
#[test]
fn the_strays_parent_watch_is_dropped_unless_another_target_owns_it() {
    let parent = temp("arm-stray");
    std::fs::create_dir_all(&parent).unwrap();
    let events = |fd: &Inotify| {
        let mut n = Vec::new();
        fd.drain(|c| n.extend(Events(c).map(|e| e.wd)));
        n
    };
    let fd = Inotify::new().unwrap();
    let dir = parent.join("late");
    arm_with(&fd, &dir, DIR_MASK, None, || std::fs::create_dir(&dir).unwrap()).unwrap();
    events(&fd);
    std::fs::write(parent.join("x"), b"").unwrap();
    assert!(events(&fd).is_empty(), "the stray parent watch is gone");
    // The same parent, watched by another target: kept.
    let fd = Inotify::new().unwrap();
    let owned = fd.add(&parent, DIR_MASK).unwrap();
    let dir2 = parent.join("late2");
    arm_with(&fd, &dir2, DIR_MASK, Some(owned), || std::fs::create_dir(&dir2).unwrap()).unwrap();
    events(&fd);
    std::fs::write(parent.join("y"), b"").unwrap();
    assert_eq!(events(&fd), vec![owned], "the other target's watch stays");
    let _ = std::fs::remove_dir_all(&parent);
}

/// A retry that fails for another reason than "missing" is an error (never a silent wait in the
/// parent for a directory that cannot come), and leaves no stray watch.
#[test]
fn a_retry_failing_for_another_reason_is_an_error_not_a_wait() {
    let parent = temp("arm-retry-err");
    std::fs::create_dir_all(&parent).unwrap();
    let fd = Inotify::new().unwrap();
    let dir = parent.join("file");
    // A regular file where the directory should come: IN_ONLYDIR refuses it with ENOTDIR.
    let r = arm_with(&fd, &dir, DIR_MASK, None, || std::fs::write(&dir, b"").unwrap());
    assert!(r.is_err(), "{r:?}");
    fd.drain(|_| {});
    std::fs::write(parent.join("z"), b"").unwrap();
    let mut n = 0;
    fd.drain(|_| n += 1);
    assert_eq!(n, 0, "no stray watch left");
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn the_shield_line_carries_a_reason_never_a_path() {
    let e = arm(&Inotify::new().unwrap(), Path::new("/nonexistent-alpheus-parent/state"), FLAG_DIR_MASK, None).unwrap_err();
    let line = shield_unwatched_line(&e);
    assert!(line.starts_with("shield: flag not watched ("), "{line}");
    assert!(!line.contains("nonexistent-alpheus-parent") && !line.contains('/'), "{line}");
    assert!(line.contains("not found"), "{line}");
    // Nor does the theme's own line.
    assert_eq!(e.reason, "not found");
}

#[test]
fn a_failed_restore_of_the_themes_mask_rearms_the_theme() {
    let cfg = temp("restore-cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let state = temp("restore-state");
    std::fs::create_dir_all(&state).unwrap();
    let mut w = Watches::start(&cfg, Some(&state.join("on"))).unwrap();
    // Force the shared-descriptor case by hand, then lose the theme's directory before the restore.
    let theme_on = w.theme_on();
    w.shield.as_mut().unwrap().target.on = theme_on;
    std::fs::remove_dir_all(&cfg).unwrap();
    w.settle();
    assert!(w.shield.is_none(), "the shield target gave way");
    assert!(matches!(w.theme_on(), On::Parent(_) | On::Nothing), "{:?}: re-armed, not left on a dead descriptor", w.theme_on());
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn no_flag_is_watched_without_a_shield_app() {
    assert_eq!(flag_to_watch(None), None);
    let c = alpheus_config::commands::shield_config::ShieldConfig {
        flag: "/var/lib/test-shield/on".into(),
        on: vec!["x".into()],
        off: vec!["x".into()],
        ..Default::default()
    };
    let app = crate::features::shield::app::ShieldApp::new(&c).unwrap();
    assert_eq!(flag_to_watch(Some(&app)), Some(PathBuf::from("/var/lib/test-shield/on")));
}

#[test]
fn a_symlinked_config_directory_is_announced() {
    let real = temp("link-real");
    std::fs::create_dir_all(&real).unwrap();
    let link = temp("link-link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let line = symlink_line(&link).expect("a symlink");
    assert!(line.contains("is a symlink; replacing it is not seen until restart"), "{line}");
    assert!(!line.contains("link-link") && !line.contains('/'), "never the directory's path: {line}");
    assert_eq!(symlink_line(&real), None, "a plain directory: silent");
    assert_eq!(symlink_line(&temp("link-absent")), None, "an absent one: silent");
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_dir_all(&real);
}

fn shield_scan<'a>(on: On) -> Option<ShieldScan<'a>> {
    Some((on, b"state", b"on"))
}

#[test]
fn the_flag_records_count_only_for_its_name() {
    for mask in [libc::IN_CREATE, libc::IN_DELETE, libc::IN_MOVED_TO, libc::IN_MOVED_FROM] {
        let r = record(5, mask, "on");
        let b = scan(&r, None, shield_scan(On::Dir(5)), &no_link);
        assert_eq!(b, Batch { shield: true, ..Batch::default() }, "{mask:#x}");
    }
    for other in ["on.tmp", "other", "", "ON"] {
        let r = record(5, libc::IN_CREATE, other);
        assert_eq!(scan(&r, None, shield_scan(On::Dir(5)), &no_link), Batch::default(), "{other}");
    }
    let dir_named_on = record(5, libc::IN_CREATE | libc::IN_ISDIR, "on");
    assert_eq!(scan(&dir_named_on, None, shield_scan(On::Dir(5)), &no_link), Batch::default());
    let other_wd = record(6, libc::IN_CREATE, "on");
    assert_eq!(scan(&other_wd, None, shield_scan(On::Dir(5)), &no_link), Batch::default());
    // Its content never matters: a write to the flag is not a trigger.
    let written = record(5, libc::IN_CLOSE_WRITE | libc::IN_MODIFY, "on");
    assert_eq!(scan(&written, None, shield_scan(On::Dir(5)), &no_link), Batch::default());
}

#[test]
fn the_flag_directory_appearing_or_going_rearms_the_shield_target_only() {
    let both = Batch { shield: true, shield_rearm: true, ..Batch::default() };
    let p = On::Parent(2);
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "state"), None, shield_scan(p), &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_MOVED_TO | libc::IN_ISDIR, "state"), None, shield_scan(p), &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "other"), None, shield_scan(p), &no_link), Batch::default());
    for gone in [libc::IN_DELETE_SELF, libc::IN_MOVE_SELF, libc::IN_IGNORED] {
        assert_eq!(scan(&record(4, gone, ""), None, shield_scan(On::Dir(4)), &no_link), both, "{gone:#x}");
    }
    // With both targets armed, the theme's directory going leaves the shield alone, and back.
    let theme = Some((On::Dir(3), &b"alpheus"[..]));
    let b = scan(&record(3, libc::IN_DELETE_SELF, ""), theme, shield_scan(On::Dir(4)), &no_link);
    assert_eq!(b, Batch { theme: true, rearm: true, ..Batch::default() });
    let b = scan(&record(4, libc::IN_DELETE_SELF, ""), theme, shield_scan(On::Dir(4)), &no_link);
    assert_eq!(b, both);
}

#[test]
fn an_overflow_rereads_both() {
    let r = record(-1, libc::IN_Q_OVERFLOW, "");
    let theme = Some((On::Dir(3), &b"alpheus"[..]));
    let b = scan(&r, theme, shield_scan(On::Dir(4)), &no_link);
    assert_eq!(b, Batch { theme: true, shield: true, ..Batch::default() });
    assert_eq!(scan(&r, None, None, &no_link), Batch::default(), "no target, nothing to re-read");
}

#[test]
fn a_failed_theme_target_leaves_the_shield_target_and_the_converse() {
    let state = temp("both-state");
    std::fs::create_dir_all(&state).unwrap();
    let w = Watches::start(Path::new("/nonexistent-alpheus-parent/alpheus"), Some(&state.join("on"))).unwrap();
    assert!(!w.theme_armed() && w.shield_armed(), "the theme target failed, the flag's armed");
    let cfg = temp("both-cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let w = Watches::start(&cfg, Some(Path::new("/nonexistent-alpheus-parent/state/on"))).unwrap();
    assert!(w.theme_armed() && !w.shield_armed(), "the flag's directory cannot be watched: the theme's armed");
    // And a working pair: the theme still sees its file, the shield the flag.
    let mut w = Watches::start(&cfg, Some(&state.join("on"))).unwrap();
    assert!(w.theme_armed() && w.shield_armed());
    std::fs::write(cfg.join(THEME_FILE), "x\n").unwrap();
    assert_eq!(w.drain(), Batch { theme: true, ..Batch::default() });
    std::fs::write(state.join("on"), "").unwrap();
    assert_eq!(w.drain(), Batch { shield: true, ..Batch::default() });
    std::fs::remove_file(state.join("on")).unwrap();
    assert_eq!(w.drain(), Batch { shield: true, ..Batch::default() });
    let _ = std::fs::remove_dir_all(&state);
    let _ = std::fs::remove_dir_all(&cfg);
}

#[test]
fn a_shared_descriptor_drops_the_shield_target() {
    let cfg = temp("shared-cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let alias = temp("shared-alias");
    std::os::unix::fs::symlink(&cfg, &alias).unwrap();
    let mut w = Watches::start(&cfg, Some(&alias.join("on"))).unwrap();
    assert!(w.theme_armed());
    assert!(!w.shield_armed(), "one inode, one descriptor: the shield target gives way");
    // The theme's own mask came back: a close-write of a theme file is still seen.
    std::fs::write(cfg.join(THEME_FILE), "x\n").unwrap();
    assert_eq!(w.drain(), Batch { theme: true, ..Batch::default() });
    let _ = std::fs::remove_file(&alias);
    let _ = std::fs::remove_dir_all(&cfg);
}

#[test]
fn a_missing_flag_directory_is_awaited_in_its_parent() {
    let cfg = temp("missing-cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let parent = temp("missing-parent");
    std::fs::create_dir_all(&parent).unwrap();
    let state = parent.join("state");
    let flag = state.join("on");
    let mut w = Watches::start(&cfg, Some(&flag)).unwrap();
    assert!(matches!(w.shield_on(), On::Parent(_)), "{:?}", w.shield_on());
    std::fs::create_dir(parent.join("other")).unwrap();
    assert_eq!(w.drain(), Batch::default(), "another directory: nothing");
    std::fs::create_dir(&state).unwrap();
    assert_eq!(w.drain(), Batch { shield: true, shield_rearm: true, ..Batch::default() }, "it appeared");
    assert!(matches!(w.shield_on(), On::Dir(_)), "{:?}", w.shield_on());
    std::fs::write(&flag, "").unwrap();
    assert_eq!(w.drain(), Batch { shield: true, ..Batch::default() }, "the flag created");
    std::fs::rename(&flag, state.join("gone")).unwrap();
    assert_eq!(w.drain(), Batch { shield: true, ..Batch::default() }, "the flag renamed away");
    std::fs::remove_file(state.join("gone")).unwrap();
    std::fs::remove_dir(&state).unwrap();
    assert_eq!(w.drain(), Batch { shield: true, shield_rearm: true, ..Batch::default() }, "it went");
    assert!(matches!(w.shield_on(), On::Parent(_)), "back to waiting: {:?}", w.shield_on());
    let _ = std::fs::remove_dir_all(&parent);
    let _ = std::fs::remove_dir_all(&cfg);
}

#[test]
fn a_placement_change_is_noticed_between_any_two_styles() {
    use alpheus_bar::layout::placement::Placement;
    for a in BarStyle::ALL {
        for b in BarStyle::ALL {
            let (sa, sb) = (shaped(a, 0.8, ModuleColors::Icons), shaped(b, 0.8, ModuleColors::Icons));
            let differ = Placement::for_style(a, 30) != Placement::for_style(b, 30);
            assert_eq!(shape_change(&sa, &sb).placement, differ, "{a:?} -> {b:?}");
        }
    }
}
