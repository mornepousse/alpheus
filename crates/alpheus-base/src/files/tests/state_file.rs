//! Tests of the state files' hardened writer and of the files it keeps.

use crate::files::state_file::*;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;

/// A fresh scratch directory for one test (removed first, in case a run was interrupted).
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-{}-state-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn mode(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

// ---- the writer, ported from appearance.rs's mode-file tests ----

#[test]
fn a_file_is_written_whole_in_an_owner_only_directory() {
    let root = scratch("write");
    let dir = root.join("alpheus");
    write_private(&dir, "x", b"one\n").unwrap();
    assert_eq!(mode(&dir), 0o700, "created owner-only");
    assert_eq!(mode(&dir.join("x")), 0o600);
    assert_eq!(std::fs::read(dir.join("x")).unwrap(), b"one\n");
    write_private(&dir, "x", b"two\n").unwrap();
    assert_eq!(std::fs::read(dir.join("x")).unwrap(), b"two\n", "replaced");
    assert_eq!(names(&dir), ["x"], "no temporary file left behind");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_directory_open_to_others_or_a_symlink_is_refused() {
    let root = scratch("unsafe");
    let dir = root.join("alpheus");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(write_private(&dir, "x", b"").is_err(), "0755 refused");
    assert!(remove_private(&dir, "x").is_err(), "removal too");
    assert!(!dir.join("x").exists());
    std::fs::remove_dir_all(&dir).unwrap();
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
    assert!(write_private(&dir, "x", b"").is_err(), "a symlinked directory refused");
    assert!(!elsewhere.join("x").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_stale_temporary_symlink_is_never_followed() {
    let root = scratch("stale");
    let dir = root.join("alpheus");
    write_private(&dir, "x", b"old").unwrap();
    let victim = root.join("victim");
    std::fs::write(&victim, "keep").unwrap();
    std::os::unix::fs::symlink(&victim, dir.join(format!(".x.{}", std::process::id()))).unwrap();
    write_private(&dir, "x", b"new").unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
    assert_eq!(std::fs::read(dir.join("x")).unwrap(), b"new");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_failed_write_is_an_error_never_a_panic() {
    let root = scratch("blocked");
    std::fs::write(root.join("alpheus"), "a file where the directory should be").unwrap();
    assert!(write_private(&root.join("alpheus"), "x", b"").is_err());
    let dir = root.join("ok");
    std::fs::create_dir_all(dir.join("x")).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(write_private(&dir, "x", b"").is_err(), "a directory in the file's place is never replaced");
    assert!(dir.join("x").is_dir());
    assert_eq!(names(&dir), ["x"], "the temporary file removed");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_a_plain_file_name_is_accepted() {
    let root = scratch("names");
    let dir = root.join("alpheus");
    for bad in ["", ".", "..", "a/b", "../x", "a\0b"] {
        let e = write_private(&dir, bad, b"").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput, "{bad:?}");
        assert_eq!(remove_private(&dir, bad).unwrap_err().kind(), io::ErrorKind::InvalidInput, "{bad:?}");
    }
    assert!(!dir.exists(), "nothing created");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn removing_a_missing_file_or_directory_is_fine() {
    let root = scratch("remove");
    assert!(remove_private(&root.join("nowhere"), "x").is_ok(), "no directory");
    let dir = root.join("alpheus");
    write_private(&dir, "x", b"").unwrap();
    remove_private(&dir, "x").unwrap();
    assert!(!dir.join("x").exists());
    assert!(remove_private(&dir, "x").is_ok(), "already gone");
    let _ = std::fs::remove_dir_all(&root);
}

// ---- do-not-disturb ----

#[test]
fn the_do_not_disturb_file_keeps_its_name() {
    // Session scripts read this file by name.
    assert_eq!(DND_FILE, "dnd");
}

#[test]
fn do_not_disturb_is_an_empty_file_saved_and_removed() {
    let root = scratch("dnd");
    let state = root.join("alpheus");
    assert!(!dnd_on(&state), "no directory: off");
    save_dnd(&state, Some("")).unwrap();
    assert!(dnd_on(&state));
    assert_eq!(std::fs::read(state.join(DND_FILE)).unwrap(), b"", "an empty file");
    assert_eq!((mode(&state), mode(&state.join(DND_FILE))), (0o700, 0o600));
    save_dnd(&state, Some("")).unwrap();
    assert!(dnd_on(&state), "on twice: still on");
    save_dnd(&state, None).unwrap();
    assert!(!dnd_on(&state) && !state.join(DND_FILE).exists(), "off: no file");
    save_dnd(&state, None).unwrap();
    assert_eq!(names(&state), Vec::<String>::new(), "off twice: nothing left");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn read_dnd_returns_the_text_capped() {
    let root = scratch("dnd-read");
    let state = root.join("alpheus");
    assert_eq!(read_dnd(&state), None, "no directory");
    write_private(&state, DND_FILE, b"until 123\n").unwrap();
    assert_eq!(read_dnd(&state).as_deref(), Some("until 123\n"));
    write_private(&state, DND_FILE, &[b'x'; 1000]).unwrap();
    assert_eq!(read_dnd(&state), Some("x".repeat(64)), "the first 64 bytes");
    write_private(&state, DND_FILE, b"").unwrap();
    assert_eq!(read_dnd(&state).as_deref(), Some(""), "an empty file is on");
    write_private(&state, DND_FILE, &[0xff, 0xfe]).unwrap();
    assert!(read_dnd(&state).is_some(), "lossy UTF-8, never an error");
    std::fs::remove_file(state.join(DND_FILE)).unwrap();
    let victim = root.join("victim");
    std::fs::write(&victim, "until 5").unwrap();
    std::os::unix::fs::symlink(&victim, state.join(DND_FILE)).unwrap();
    assert_eq!(read_dnd(&state), None, "a symlink");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn save_dnd_writes_or_removes() {
    let root = scratch("dnd-save");
    let state = root.join("alpheus");
    save_dnd(&state, Some("until 5\n")).unwrap();
    assert_eq!(std::fs::read_to_string(state.join(DND_FILE)).unwrap(), "until 5\n");
    assert_eq!(mode(&state.join(DND_FILE)), 0o600);
    save_dnd(&state, None).unwrap();
    assert!(!state.join(DND_FILE).exists());
    save_dnd(&state, None).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// A `dnd` that is a symlink or a directory is refused and reads as off.
#[test]
fn a_dnd_symlink_or_directory_is_refused_and_reads_as_off() {
    let root = scratch("dnd-hostile");
    let state = root.join("alpheus");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let victim = root.join("victim");
    std::fs::write(&victim, "keep").unwrap();
    std::os::unix::fs::symlink(&victim, state.join(DND_FILE)).unwrap();
    assert!(!dnd_on(&state), "a symlink, even to a regular file: off");
    save_dnd(&state, Some("")).unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep", "the link replaced, never followed");
    assert!(!std::fs::symlink_metadata(state.join(DND_FILE)).unwrap().file_type().is_symlink());
    assert!(dnd_on(&state));
    std::fs::remove_file(state.join(DND_FILE)).unwrap();
    std::fs::create_dir(state.join(DND_FILE)).unwrap();
    assert!(!dnd_on(&state), "a directory: off");
    assert!(save_dnd(&state, Some("")).is_err(), "never replaces a directory");
    assert!(save_dnd(&state, None).is_err(), "nor removes one");
    assert!(state.join(DND_FILE).is_dir() && !dnd_on(&state));
    assert_eq!(names(&state), [DND_FILE], "no temporary file left");
    let _ = std::fs::remove_dir_all(&root);
}

/// Reading checks the directory as writing does: a `dnd` in a directory open to others (or a
/// symlinked one) reads as off, whatever the file.
#[test]
fn a_dnd_in_a_directory_not_ours_reads_as_off() {
    let root = scratch("dnd-dir");
    let state = root.join("alpheus");
    save_dnd(&state, Some("")).unwrap();
    assert!(dnd_on(&state));
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!dnd_on(&state), "open to others: off");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let link = root.join("link");
    std::os::unix::fs::symlink(&state, &link).unwrap();
    assert!(!dnd_on(&link), "a symlinked directory: off");
    assert!(dnd_on(&state));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_timer_file_round_trips_and_goes_when_idle() {
    let root = scratch("timer");
    let state = root.join("alpheus");
    assert_eq!(read_timer(&state), None, "no directory");
    save_timer(&state, Some("countdown paused 1000 2000\n")).unwrap();
    assert_eq!(mode(&state), 0o700, "created owner-only");
    assert_eq!(read_timer(&state).as_deref(), Some("countdown paused 1000 2000\n"));
    assert_eq!(mode(&state.join(TIMER_FILE)), 0o600);
    save_timer(&state, None).unwrap();
    assert_eq!(read_timer(&state), None);
    assert!(!state.join(TIMER_FILE).exists(), "idle: no file");
    save_timer(&state, None).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_timer_file_is_read_capped_and_never_through_a_symlink() {
    let root = scratch("timer-cap");
    let state = root.join("alpheus");
    save_timer(&state, Some(&"x".repeat(256))).unwrap();
    assert_eq!(read_timer(&state), Some("x".repeat(256)), "the cap itself is read whole");
    save_timer(&state, Some(&"x".repeat(257))).unwrap();
    assert_eq!(read_timer(&state).as_deref(), Some(""), "one byte over: refused, not truncated");
    save_timer(&state, Some(&"countdown paused 1 1000\n".repeat(1 << 16))).unwrap();
    assert_eq!(read_timer(&state).as_deref(), Some(""), "a huge file: refused");
    save_timer(&state, None).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", state.join(TIMER_FILE)).unwrap();
    assert_eq!(read_timer(&state), None, "a symlink");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn read_private_reads_caps_and_refuses() {
    let root = scratch("read");
    let dir = root.join("alpheus");
    assert_eq!(read_private(&dir, "f", 8), PrivateRead::Absent, "no directory");
    write_private(&dir, "f", b"abc").unwrap();
    assert_eq!(read_private(&dir, "f", 8), PrivateRead::Bytes(b"abc".to_vec()));
    assert_eq!(read_private(&dir, "g", 8), PrivateRead::Absent);
    write_private(&dir, "f", b"123456789").unwrap();
    assert_eq!(read_private(&dir, "f", 8), PrivateRead::TooLarge(b"12345678".to_vec()), "cap + 1 bytes: the first cap kept");
    write_private(&dir, "f", b"12345678").unwrap();
    assert_eq!(read_private(&dir, "f", 8), PrivateRead::Bytes(b"12345678".to_vec()), "exactly the cap");
    std::os::unix::fs::symlink(dir.join("f"), dir.join("link")).unwrap();
    assert_eq!(read_private(&dir, "link", 8), PrivateRead::NotOurs, "a symlink");
    std::fs::create_dir(dir.join("d")).unwrap();
    assert_eq!(read_private(&dir, "d", 8), PrivateRead::NotOurs, "a directory named like the file");
    assert_eq!(read_private(&dir, "../f", 8), PrivateRead::NotOurs, "not a plain name");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(read_private(&dir, "f", 8), PrivateRead::NotOurs, "a directory open to others");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_wallpaper_file_round_trips_and_refuses_a_path() {
    let state_dir = scratch("wallpaper-file").join("alpheus");
    assert_eq!(read_wallpaper(&state_dir), None, "nothing saved yet");
    save_wallpaper(&state_dir, " my wall.png").unwrap();
    assert_eq!(read_wallpaper(&state_dir).as_deref(), Some(" my wall.png"), "a name with spaces kept as it is");
    assert!(save_wallpaper(&state_dir, "../x.png").is_err(), "a path is never written");
    write_private(&state_dir, WALLPAPER_FILE, b"../x.png\n").unwrap();
    assert_eq!(read_wallpaper(&state_dir), None, "a path is never read back");
    write_private(&state_dir, WALLPAPER_FILE, &[b'a'; 5000]).unwrap();
    assert_eq!(read_wallpaper(&state_dir), None, "too long");
    let _ = std::fs::remove_dir_all(state_dir.parent().unwrap());
}

// ---- the notepad's renames ----

/// A 0700 directory holding the given files.
fn dir_with(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = scratch(name).join("alpheus");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    for (f, text) in files {
        write_private(&dir, f, text.as_bytes()).unwrap();
    }
    dir
}

#[test]
fn a_rename_never_replaces() {
    let d = dir_with("rename-keeps", &[("a", "one"), ("b", "two")]);
    assert_eq!(rename_private(&d, "a", "b").unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(d.join("a")).unwrap(), b"one");
    assert_eq!(std::fs::read(d.join("b")).unwrap(), b"two");
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn a_rename_moves_a_file_of_ours() {
    let d = dir_with("rename-moves", &[("a", "one")]);
    rename_private(&d, "a", "b").unwrap();
    assert_eq!(std::fs::read(d.join("b")).unwrap(), b"one");
    assert_eq!(mode(&d.join("b")), 0o600);
    assert_eq!(names(&d), ["b"], "the old name is gone");
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn a_rename_moves_only_a_regular_file() {
    let d = dir_with("rename-regular", &[]);
    let outside = d.parent().unwrap().join("outside");
    std::fs::write(&outside, "secret").unwrap();
    std::os::unix::fs::symlink(&outside, d.join("a")).unwrap();
    assert_eq!(rename_private(&d, "a", "b").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert!(d.join("a").symlink_metadata().unwrap().file_type().is_symlink(), "the link stays");
    assert_eq!(std::fs::read(&outside).unwrap(), b"secret");
    assert!(!d.join("b").exists());
    std::fs::create_dir(d.join("dir")).unwrap();
    assert_eq!(rename_private(&d, "dir", "b").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert!(d.join("dir").is_dir());
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn a_missing_source_is_not_found() {
    let d = dir_with("rename-missing", &[]);
    assert_eq!(rename_private(&d, "a", "b").unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(rename_over_private(&d, "a", "b").unwrap_err().kind(), io::ErrorKind::NotFound);
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn a_rename_needs_plain_names_and_our_directory() {
    let d = dir_with("rename-plain", &[("a", "one")]);
    for (from, to) in [("a", "../x"), ("../a", "x"), ("a", ""), ("a", "x/y")] {
        assert_eq!(rename_private(&d, from, to).unwrap_err().kind(), io::ErrorKind::InvalidInput, "{from} {to}");
        assert_eq!(rename_over_private(&d, from, to).unwrap_err().kind(), io::ErrorKind::InvalidInput, "{from} {to}");
    }
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(rename_private(&d, "a", "b").is_err());
    assert!(rename_over_private(&d, "a", "b").is_err());
    assert_eq!(names(&d), ["a"], "nothing moved");
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn rename_over_replaces_only_a_file_of_ours() {
    let d = dir_with("rename-over", &[("a", "one"), ("b", "two")]);
    rename_over_private(&d, "a", "b").unwrap();
    assert_eq!(std::fs::read(d.join("b")).unwrap(), b"one");
    assert!(!d.join("a").exists());
    write_private(&d, "a", b"three").unwrap();
    let outside = d.parent().unwrap().join("outside");
    std::fs::write(&outside, "secret").unwrap();
    std::fs::remove_file(d.join("b")).unwrap();
    std::os::unix::fs::symlink(&outside, d.join("b")).unwrap();
    assert_eq!(rename_over_private(&d, "a", "b").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(std::fs::read(d.join("a")).unwrap(), b"three", "the source stays");
    assert_eq!(std::fs::read(&outside).unwrap(), b"secret", "the link's target is untouched");
    std::fs::remove_file(d.join("b")).unwrap();
    std::fs::create_dir(d.join("b")).unwrap();
    assert_eq!(rename_over_private(&d, "a", "b").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert!(d.join("a").exists() && d.join("b").is_dir());
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}
