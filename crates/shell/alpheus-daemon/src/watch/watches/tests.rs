//! The tests of `Watches` and of `arm.rs`: they read the targets' private fields, so they stay a child.

use super::arm::{arm, arm_with};
use super::*;
use crate::watch::scan::THEME_FILES;
use crate::watch::tests::reload::temp;
use alpheus_base::sys::inotify::events::Events;
use alpheus_common::theme::settings::THEME_FILE;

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
