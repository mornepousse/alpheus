//! The tests of `scan/apps.rs`.

use super::testing::*;
use crate::desktop::desktop_entry::DesktopEntry;
use crate::scan::apps::{MAX_DESKTOP_FILE, scan_apps, scan_apps_capped};
use crate::scan::apps::{MAX_FILES_PER_DIR, desktop_files};
use crate::scan::commands::MAX_ENTRIES_PER_PATH_DIR;
use crate::scan::commands::{scan_commands, scan_commands_capped};
use crate::scan::scan_env::ScanEnv;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

fn running_as_root() -> bool {
    // SAFETY: geteuid(2) cannot fail.
    unsafe { libc::geteuid() == 0 }
}

fn ids(apps: &[DesktopEntry]) -> Vec<&str> {
    apps.iter().map(|a| a.id.as_str()).collect()
}

#[test]
fn apps_are_sorted_by_name_and_the_first_id_wins() {
    let (r, env) = tree("sorted");
    let apps = scan_apps(&env);
    assert_eq!(
        ids(&apps),
        [
            "org.example.Mail.desktop",
            "org.example.Player.desktop",
            "kde-example-settings.desktop",
            "org.example.Terminal.desktop",
            "org.example.Linked.desktop",
            "only-user.desktop"
        ]
    );
    let terminal = apps.iter().find(|a| a.id == "org.example.Terminal.desktop").unwrap();
    assert_eq!((terminal.name.as_str(), terminal.path.starts_with(r.join("user"))), ("Example Terminal (user)", true));
}

#[test]
fn user_override_masks_and_broken_override_is_ignored() {
    let (r, env) = tree("override");
    let apps = scan_apps(&env);
    assert!(!apps.iter().any(|a| a.id == "org.example.Browser.desktop"), "a NoDisplay override hides the system entry");
    let mail = apps.iter().find(|a| a.id == "org.example.Mail.desktop").expect("a broken override counts as absent");
    assert_eq!((mail.name.as_str(), mail.path.starts_with(r.join("system"))), ("Example Mail", true));
    // An override above MAX_DESKTOP_FILE, and an unreadable one: absent too.
    let mut huge = String::from("[Desktop Entry]\nType=Application\nName=Huge\nExec=huge\n");
    huge.push_str(&"# padding\n".repeat(MAX_DESKTOP_FILE as usize / 10 + 1));
    fs::write(r.join("user/applications/org.example.Player.desktop"), huge).unwrap();
    fs::create_dir_all(r.join("user/applications/kde")).unwrap();
    let locked = r.join("user/applications/kde/example-settings.desktop");
    fs::write(&locked, "[Desktop Entry]\nType=Application\nName=Locked\nExec=locked\n").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let apps = scan_apps(&env);
    let name = |id: &str| apps.iter().find(|a| a.id == id).map(|a| a.name.clone());
    assert_eq!(name("org.example.Player.desktop").as_deref(), Some("example player"));
    if !running_as_root() {
        assert_eq!(name("kde-example-settings.desktop").as_deref(), Some("Example Settings"));
    }
    // The usual two-line override ("[Desktop Entry]" + NoDisplay=true) hides the system entry.
    fs::write(r.join("user/applications/org.example.Mail.desktop"), "[Desktop Entry]\nNoDisplay=true\n").unwrap();
    assert!(!scan_apps(&env).iter().any(|a| a.id == "org.example.Mail.desktop"));
}

#[test]
fn a_non_utf8_override_is_ignored() {
    let (r, env) = tree("non-utf8");
    fs::write(r.join("user/applications/org.example.Terminal.desktop"), b"[Desktop Entry]\nName=\xff\nExec=x\n").unwrap();
    let apps = scan_apps(&env);
    let terminal = apps.iter().find(|a| a.id == "org.example.Terminal.desktop").expect("a non-UTF-8 override counts as absent");
    assert_eq!((terminal.name.as_str(), terminal.path.starts_with(r.join("system"))), ("Example Terminal (system)", true));
}

/// The case above also lacks `Type=`, so it is masked whether or not the bytes are read as
/// UTF-8 (`parse` itself rejects a missing `Type`). This one is otherwise a complete,
/// showable entry: only its invalid byte distinguishes the two readings.
#[test]
fn a_non_utf8_name_in_an_otherwise_valid_override_is_ignored() {
    let (r, env) = tree("non-utf8-valid");
    fs::write(r.join("user/applications/org.example.Terminal.desktop"), b"[Desktop Entry]\nType=Application\nName=\xff\nExec=x\n").unwrap();
    let apps = scan_apps(&env);
    let terminal = apps.iter().find(|a| a.id == "org.example.Terminal.desktop").expect("a non-UTF-8 override counts as absent");
    assert_eq!((terminal.name.as_str(), terminal.path.starts_with(r.join("system"))), ("Example Terminal (system)", true));
}

/// Two symlinks in the same applications dir resolving to the same subdirectory (an alias):
/// the `seen` dedup by (dev, ino) walks that directory once, through whichever symlink is
/// visited first. Sorting by file name before walking makes that choice (and hence the
/// resulting id) independent of readdir's own order.
#[test]
fn two_aliases_to_the_same_subdirectory_give_a_stable_id() {
    let r = temp("aliases");
    let apps_dir = r.join("applications");
    let real = apps_dir.join("real");
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join("app.desktop"), "[Desktop Entry]\nType=Application\nName=Aliased App\nExec=aliased-app\n").unwrap();
    // Created in an order that does not match the expected (sorted) walk order, so a
    // dependency on readdir order would likely show up as the wrong id picked.
    symlink(&real, apps_dir.join("zzz-alias")).unwrap();
    symlink(&real, apps_dir.join("aaa-alias")).unwrap();
    let env =
        ScanEnv { app_dirs: vec![apps_dir], path_dirs: vec![programs(&r, &["aliased-app"])], locale: None, desktops: vec![], recent: None };
    assert_eq!(ids(&scan_apps(&env)), ["aaa-alias-app.desktop"], "the alphabetically-first alias claims the id");
}

#[test]
fn symlink_loops_and_unreadable_dirs_do_not_abort_the_scan() {
    let (r, env) = tree("loops");
    let before = scan_apps(&env).len();
    symlink(r.join("user/applications"), r.join("user/applications/loop")).unwrap();
    let locked = r.join("user/applications/locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("hidden-away.desktop"), "[Desktop Entry]\nType=Application\nName=Hidden away\nExec=x\n").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let apps = scan_apps(&env);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    if !running_as_root() {
        assert_eq!(apps.len(), before, "{:?}", ids(&apps));
    }
    assert!(ids(&apps).contains(&"only-user.desktop"));
}

/// Through the `*_capped` functions with small limits: the real ones
/// (4,096 apps, 20,000 commands) would write 24,000 files per test run.
#[test]
fn the_catalog_is_capped() {
    let r = temp("caps");
    let apps_dir = r.join("applications");
    fs::create_dir_all(&apps_dir).unwrap();
    for i in 0..8 {
        let text = format!("[Desktop Entry]\nType=Application\nName=App {i}\nExec=app-{i}\n");
        fs::write(apps_dir.join(format!("app-{i}.desktop")), text).unwrap();
    }
    let names: Vec<String> = (0..8).map(|i| format!("app-{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let env = ScanEnv {
        app_dirs: vec![apps_dir],
        path_dirs: vec![programs(&r.join("progs"), &names)],
        locale: None,
        desktops: vec![],
        recent: None,
    };
    assert_eq!(scan_apps_capped(&env, 5, MAX_FILES_PER_DIR).len(), 5);
    assert_eq!(scan_apps(&env).len(), 8);
    let bin = r.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for i in 0..8 {
        executable(&bin.join(format!("cmd-{i}")));
    }
    assert_eq!(scan_commands_capped(std::slice::from_ref(&bin), 5, MAX_ENTRIES_PER_PATH_DIR).len(), 5);
    assert_eq!(scan_commands(&[bin]).len(), 8);
}

#[test]
fn the_walk_looks_at_a_bounded_number_of_entries() {
    let r = temp("entries");
    fs::create_dir_all(r.join("sub")).unwrap();
    for i in 0..50 {
        fs::write(r.join(format!("note-{i}.txt")), "").unwrap();
        fs::write(r.join(format!("sub/other-{i}.txt")), "").unwrap();
    }
    let (files, looked) = desktop_files(&r, 20);
    assert_eq!((files.len(), looked), (0, 20), "entries that are not .desktop files count too");
    assert_eq!(desktop_files(&r, 1000).1, 101, "every entry, the subdirectory and its files included");
}
