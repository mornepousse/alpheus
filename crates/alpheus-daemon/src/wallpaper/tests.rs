use super::*;
use crate::launcher::config::LauncherConfig;
use crate::launcher::testing::TempDir;

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn configured() -> WallpaperConfig {
    WallpaperConfig { dir: "/srv/walls".into(), ..WallpaperConfig::default() }
}

#[test]
fn wallpaper_is_off_by_default() {
    let w = LauncherConfig::default().wallpaper;
    assert!(!w.enabled());
    assert!(w.remember, "remember defaults to true");
    assert_eq!(LauncherConfig::from_text("").unwrap().wallpaper, w);
    assert!(validate(&w).is_ok());
    // A dir is the feature on; parsed from the file as written.
    let c = LauncherConfig::from_text("[wallpaper]\ndir = \"~/Walls\"\nremember = false\n").unwrap();
    assert!(c.wallpaper.enabled() && !c.wallpaper.remember);
}

#[test]
fn a_dir_alone_is_the_feature_on_and_the_folder_is_checked() {
    let w = WallpaperConfig { dir: "/srv/walls".into(), ..WallpaperConfig::default() };
    assert!(w.enabled() && validate(&w).is_ok(), "no setter is needed");
    // The folder is absolute or under `~/`, and never reaches the message.
    for dir in ["walls", "~walls", "/srv/wa\0lls"] {
        let e = validate(&WallpaperConfig { dir: dir.into(), ..configured() }).unwrap_err();
        assert!(e.contains("wallpaper.dir") && !e.contains("walls"), "{e}");
    }
    assert!(validate(&WallpaperConfig { dir: "~/Walls".into(), ..configured() }).is_ok());
}

#[test]
fn then_takes_file_at_most_once_whole() {
    let with_then = |then: &[&str]| WallpaperConfig { then: argv(then), ..configured() };
    assert!(validate(&with_then(&[])).is_ok());
    assert!(validate(&with_then(&["matugen", "image", "{file}"])).is_ok());
    assert!(validate(&with_then(&["my-reload"])).is_ok(), "{{file}} is optional in then");
    for bad in [&["matugen", "{file}", "{file}"][..], &["matugen", "--image={file}"], &["{file}"], &["", "x"]] {
        let e = validate(&with_then(bad)).unwrap_err();
        assert!(e.contains("wallpaper.then"), "{bad:?}: {e}");
    }
}

#[test]
fn an_unknown_wallpaper_key_is_refused() {
    let d = TempDir::new("wallpaper-unknown-key");
    let path = d.join("launcher.toml");
    std::fs::write(&path, "rows = 12\n[wallpaper]\ndir = \"/srv/walls\"\nset = [\"swaybg\", \"-i\", \"{file}\"]\nevery = \"30m\"\n")
        .unwrap();
    let (c, warning) = LauncherConfig::load(&path);
    let warning = warning.expect("a warning");
    assert!(warning.contains("launcher.toml invalid") && warning.contains("every"), "{warning}");
    assert_eq!(c, LauncherConfig::default(), "defaults kept");
}

#[test]
fn resolve_dir_expands_home_and_refuses_relative() {
    let home = Path::new("/home/someone");
    assert_eq!(resolve_dir("~/Walls", Some(home)), Some(PathBuf::from("/home/someone/Walls")));
    assert_eq!(resolve_dir("/srv/walls", Some(home)), Some(PathBuf::from("/srv/walls")));
    assert_eq!(resolve_dir("/srv/walls", None), Some(PathBuf::from("/srv/walls")));
    assert_eq!(resolve_dir("~/Walls", None), None, "no home: never a relative folder");
    assert_eq!(resolve_dir("~/Walls", Some(Path::new("relative-home"))), None);
    // A home that is not UTF-8: the path would change on its way into the setter's argv.
    use std::os::unix::ffi::OsStrExt;
    let odd = Path::new(std::ffi::OsStr::from_bytes(b"/home/some\xffone"));
    assert_eq!(resolve_dir("~/Walls", Some(odd)), None, "a folder that is not UTF-8 is refused");
    for dir in ["", "walls", "~", "~walls", "./walls"] {
        assert_eq!(resolve_dir(dir, Some(home)), None, "{dir:?}");
    }
}

#[test]
fn the_folder_listing_keeps_images_sorted_and_bounded() {
    let d = TempDir::new("wallpaper-listing");
    for name in ["b.JPG", "a.png", "notes.txt", "line\nbreak.png"] {
        std::fs::write(d.join(name), b"x").unwrap();
    }
    std::fs::create_dir(d.join("c.png")).unwrap();
    std::os::unix::fs::symlink(d.join("a.png"), d.join("link.jpg")).unwrap();
    std::os::unix::fs::symlink(d.join("c.png"), d.join("dirlink.jpeg")).unwrap();
    std::os::unix::fs::symlink(d.join("absent.png"), d.join("dangling.png")).unwrap();

    let l = list(&d, 3).unwrap();
    assert_eq!(l.names, ["a.png", "b.JPG", "link.jpg"], "images only, files or links to files, sorted");
    assert!(!l.cut);

    std::fs::write(d.join("0.jpeg"), b"x").unwrap();
    let l = list(&d, 3).unwrap();
    assert!(l.cut, "four images, cap 3");
    assert_eq!(l.names.len(), 3);
    assert!(l.names.is_sorted(), "{:?}", l.names);

    let d = TempDir::new("wallpaper-listing-cap");
    for name in ["b.JPG", "a.png"] {
        std::fs::write(d.join(name), b"x").unwrap();
    }
    let l = list(&d, 2).unwrap();
    assert_eq!((l.names.as_slice(), l.cut), (&["a.png".to_string(), "b.JPG".to_string()][..], false));
    std::fs::write(d.join("c.jpeg"), b"x").unwrap();
    let l = list(&d, 2).unwrap();
    assert!(l.cut);
    assert_eq!(l.names.len(), 2);

    assert!(list(&d.join("absent"), 2).is_err());
}

/// A name that would draw other than it reads (a right-to-left override, a mark, a line separator)
/// is not listed, so the level never shows a spoofed name.
#[test]
fn a_name_with_a_formatting_character_is_not_listed() {
    let d = TempDir::new("wallpaper-listing-format");
    for name in ["plain.png", "evil\u{202E}gnp.exe.png", "mark\u{200F}.png", "iso\u{2066}late.png", "sep\u{2028}x.png", "bom\u{FEFF}.png"] {
        std::fs::write(d.join(name), b"x").unwrap();
    }
    assert_eq!(list(&d, 10).unwrap().names, ["plain.png"]);
}

/// The listing is sorted whatever order the folder yields: names created scrambled, enough of them
/// that a folder already in order by chance is unlikely.
#[test]
fn the_listing_is_sorted_whatever_the_folders_order() {
    let d = TempDir::new("wallpaper-listing-order");
    let created = ["k.png", "c.png", "q.png", "a.png", "m.png", "x.png", "f.png", "b.png", "t.png", "h.png", "z.png", "d.png"];
    for name in created {
        std::fs::write(d.join(name), b"x").unwrap();
    }
    let mut sorted = created.map(String::from).to_vec();
    sorted.sort();
    assert_eq!(list(&d, MAX_FILES).unwrap().names, sorted);
}

#[test]
fn image_names_are_matched_by_extension_in_any_case() {
    for name in ["a.png", "a.JPG", "a.Jpeg", "my wall.png"] {
        assert!(is_image_name(name), "{name}");
    }
    // What the daemon cannot decode is not listed.
    for name in ["a.webp", "a.BMP", "a.gif", "png", ".png", "a.png.txt", "a.tiff", "a", "a."] {
        assert!(!is_image_name(name), "{name}");
    }
}

#[test]
fn a_name_with_a_slash_or_dotdot_is_refused() {
    for name in ["a/b.png", "..", ".", "", "a\0.png", "/a.png"] {
        assert!(!is_plain_name(name), "{name:?}");
    }
    for name in ["my wall.png", "..a.png", ".hidden.png", "a..png"] {
        assert!(is_plain_name(name), "{name:?}");
    }
}

#[test]
fn fill_keeps_a_name_with_spaces_in_one_argument() {
    let file = Path::new("/srv/walls/my wall -x.png");
    assert_eq!(
        fill(&argv(&["swaybg", "-m", "fill", "-i", "{file}"]), file),
        argv(&["swaybg", "-m", "fill", "-i", "/srv/walls/my wall -x.png"])
    );
    // Only the whole element: a part is never substituted.
    assert_eq!(fill(&argv(&["my-reload", "x{file}"]), file), argv(&["my-reload", "x{file}"]));
    assert_eq!(fill(&argv(&["my-reload"]), file), argv(&["my-reload"]));
}

#[test]
fn next_after_wraps_and_starts_at_the_first() {
    let names = argv(&["a.png", "b.png", "c.png"]);
    assert_eq!(next_after(&names, None), Some("a.png"));
    assert_eq!(next_after(&names, Some("a.png")), Some("b.png"));
    assert_eq!(next_after(&names, Some("c.png")), Some("a.png"), "wraps");
    assert_eq!(next_after(&names, Some("gone.png")), Some("a.png"), "unknown: the first");
    assert_eq!(next_after(&[], Some("a.png")), None);
    assert_eq!(next_after(&argv(&["a.png"]), Some("a.png")), Some("a.png"));
}

/// The configuration reference's `[wallpaper]` example is valid as written (the test reads
/// docs/configuration.md itself, so the example cannot drift).
#[test]
fn the_configuration_references_wallpaper_example_parses() {
    let reference = include_str!("../../../../docs/configuration.md");
    let block = reference
        .split("```toml\n")
        .skip(1)
        .map(|b| b.split("```").next().unwrap_or(""))
        .find(|b| b.contains("[wallpaper]"))
        .expect("a toml block with [wallpaper] in docs/configuration.md");
    let c = LauncherConfig::from_text(block).unwrap();
    assert!(c.wallpaper.enabled() && c.wallpaper.remember);
}

#[test]
fn color_defaults_to_black() {
    assert_eq!(WallpaperConfig::default().color, "#000000");
    assert_eq!(parse_color(&WallpaperConfig::default().color), Some(0));
    assert_eq!(LauncherConfig::from_text("[wallpaper]\ncolor = \"#102030\"\n").unwrap().wallpaper.color, "#102030");
    assert_eq!(LauncherConfig::from_text("").unwrap().wallpaper.color, "#000000");
}

#[test]
fn color_parsed() {
    assert_eq!(parse_color("#1e2a3b"), Some(0x1e2a3b));
    assert_eq!(parse_color("#1E2A3B"), Some(0x1e2a3b));
    assert_eq!(parse_color("#ffffff"), Some(0xffffff));
}

#[test]
fn a_bad_color_is_refused_naming_the_key() {
    for bad in ["red", "#12345", "#1234567", "#gg0000", "", "1e2a3b", "#+12345", "#12 456", "#１２３４５６"] {
        let w = WallpaperConfig { color: bad.into(), ..WallpaperConfig::default() };
        let e = validate(&w).unwrap_err();
        assert!(e.contains("wallpaper.color"), "{e}");
        assert!(bad.is_empty() || !e.contains(bad), "the value never reaches the message: {e}");
        assert_eq!(parse_color(bad), None, "{bad:?}");
    }
    assert!(validate(&WallpaperConfig { color: "#1e2a3b".into(), ..WallpaperConfig::default() }).is_ok());
}

#[test]
fn retired_keys_warn_once_and_are_ignored() {
    // A 0.4.x file: still loads, the feature is on, one note per retired key, no value in any.
    let c =
        LauncherConfig::from_text("[wallpaper]\ndir = \"/srv/walls\"\nset = [\"swaybg\", \"-i\", \"{file}\"]\nrestart = true\n").unwrap();
    assert!(c.wallpaper.enabled());
    assert_eq!(c.wallpaper.retired_keys(), ["set", "restart"]);
    let notes: Vec<&String> = c.notes.iter().filter(|n| n.starts_with("wallpaper.")).collect();
    assert_eq!(notes.len(), 2, "{:?}", c.notes);
    assert_eq!(notes[0], "wallpaper.set is no longer read: alpheus draws the wallpaper; remove it, and the setter your session starts");
    assert_eq!(notes[1], "wallpaper.restart is no longer read: remove it");
    assert!(notes.iter().all(|n| !n.contains("swaybg") && !n.contains("{file}")), "{notes:?}");
    // Whatever the value's type, the key is ignored, not refused.
    let c = LauncherConfig::from_text("[wallpaper]\nset = \"anything\"\n").unwrap();
    assert_eq!(c.wallpaper.retired_keys(), ["set"]);
    // Absent: no note.
    let c = LauncherConfig::from_text("[wallpaper]\ndir = \"/srv/walls\"\n").unwrap();
    assert!(c.wallpaper.retired_keys().is_empty() && c.notes.iter().all(|n| !n.starts_with("wallpaper.")), "{:?}", c.notes);
}

#[test]
fn an_unknown_key_is_still_refused() {
    let e = LauncherConfig::from_text("[wallpaper]\nsett = []\n").unwrap_err();
    assert!(e.contains("sett"), "{e}");
}

/// The start logs them: `settings` hands the notes back among the warnings, once.
#[test]
fn the_start_warns_of_retired_keys() {
    let d = TempDir::new("wallpaper-retired-start");
    std::fs::write(crate::launcher::config::config_path(&d), "[wallpaper]\ndir = \"/srv/walls\"\nset = [\"swaybg\"]\n").unwrap();
    let (_, warnings, w) = crate::startup::settings(&d);
    assert!(w.enabled());
    let about: Vec<_> = warnings.iter().filter(|n| n.starts_with("wallpaper.set")).collect();
    assert_eq!(about.len(), 1, "{warnings:?}");
    assert!(warnings.iter().all(|n| !n.contains("swaybg")), "{warnings:?}");
}
