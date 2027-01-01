//! The notes file's tests: reads, refusals and atomic writes.

use crate::disk::store::{
    Loaded, SAVE_AFTER, first_bytes, list, load, read_current, read_pins, renumber, reopen, save, save_deadline, set_aside, write_current,
    write_pins,
};
use crate::edit::keys::NoteKey;
use crate::edit::notes::Notes;
use crate::edit::refusal::Refusal;
use crate::tabs::files::FIRST as FILE;
use crate::tabs::files::{CLOSED, CURRENT};
use crate::text::pad::CAP;
use alpheus_base::files::state_file::write_private;
use alpheus_common::temp_path::TempPath;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

fn mode(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

/// A state directory (0700, as `write_private` makes it) holding `bytes` as the notes file.
fn state_with(t: &TempPath, bytes: &[u8]) -> PathBuf {
    let dir = t.join("alpheus");
    write_private(&dir, FILE, bytes).unwrap();
    dir
}

#[test]
fn load_absent_is_an_empty_pad() {
    let t = TempPath::dir("notes-absent");
    assert_eq!(load(&t.join("alpheus"), FILE), Loaded::Text(String::new()));
}

#[test]
fn load_reads_plain_text_as_is() {
    let t = TempPath::dir("notes-read");
    let dir = state_with(&t, "buy milk\n    café".as_bytes());
    assert_eq!(load(&dir, FILE), Loaded::Text("buy milk\n    café".to_string()));
}

/// A file `clean` would change (edited outside the pad: CRLF, a tab, a control) opens read only,
/// shown cleaned, and is never silently rewritten.
#[test]
fn a_file_with_tabs_or_controls_opens_read_only_cleaned() {
    let t = TempPath::dir("notes-unclean");
    let dir = state_with(&t, "buy milk\r\n\tcafé\u{7}".as_bytes());
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::NotClean, "buy milk\n    café".to_string()));
    // Cleaning grows a tab to four spaces: what is shown is still capped.
    let dir = state_with(&t, "\t".repeat(CAP / 2).as_bytes());
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::NotClean, " ".repeat(CAP)));
}

/// A file too large or not UTF-8 shows its first CAP bytes read only (lossy, cleaned, a scalar
/// cut by the cap dropped whole).
#[test]
fn load_refuses_too_large_and_not_utf8_showing_their_start() {
    let t = TempPath::dir("notes-refuse");
    let dir = state_with(&t, &vec![b'a'; CAP + 1]);
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::TooLarge, "a".repeat(CAP)));
    let dir = state_with(&t, &[0xff, b'x', 0xfe]);
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::NotUtf8, "\u{fffd}x\u{fffd}".to_string()));
    let dir = state_with(&t, &vec![b'a'; CAP]);
    assert_eq!(load(&dir, FILE), Loaded::Text("a".repeat(CAP)));
    // A four-byte scalar straddles the cap (three of its bytes inside): dropped whole, never shown
    // as U+FFFD (which would fit exactly).
    let mut bytes = vec![b'a'; CAP - 3];
    bytes.extend_from_slice("😀 and more".as_bytes());
    let dir = state_with(&t, &bytes);
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::TooLarge, "a".repeat(CAP - 3)));
    // A large file edited elsewhere: its start shown cleaned.
    let mut bytes = b"x\r\ny\t".to_vec();
    bytes.extend(vec![b'z'; CAP]);
    let dir = state_with(&t, &bytes);
    let Loaded::Refused(Refusal::TooLarge, shown) = load(&dir, FILE) else { panic!("too large") };
    assert!(shown.starts_with("x\ny    zz"), "{:?}", shown.get(..12));
    assert!(shown.len() <= CAP);
}

#[test]
fn load_maps_a_file_that_is_not_ours_or_unreadable() {
    let t = TempPath::dir("notes-ours");
    let dir = state_with(&t, b"x");
    std::fs::remove_file(dir.join(FILE)).unwrap();
    std::fs::create_dir(dir.join(FILE)).unwrap();
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::NotOurs, String::new()), "nothing behind a refused file is shown");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::NotOurs, String::new()));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir(dir.join(FILE)).unwrap();
    std::fs::write(dir.join(FILE), b"x").unwrap();
    std::fs::set_permissions(dir.join(FILE), std::fs::Permissions::from_mode(0o000)).unwrap();
    let got = load(&dir, FILE);
    // A superuser reads it anyway: only the refusal's kind matters.
    assert!(matches!(&got, Loaded::Refused(Refusal::Unreadable, t) if t.is_empty()) || matches!(got, Loaded::Text(_)), "{got:?}");
}

/// Nothing behind a symlink is ever shown: a link named `notes.txt` to a readable file of ours is
/// refused with an empty pad.
#[test]
fn a_symlinked_file_shows_nothing() {
    let t = TempPath::dir("notes-link-read");
    let dir = state_with(&t, b"x");
    let target = t.join("elsewhere");
    std::fs::write(&target, b"private elsewhere").unwrap();
    std::fs::remove_file(dir.join(FILE)).unwrap();
    std::os::unix::fs::symlink(&target, dir.join(FILE)).unwrap();
    assert_eq!(load(&dir, FILE), Loaded::Refused(Refusal::NotOurs, String::new()));
}

#[test]
fn save_is_private_and_atomic() {
    let t = TempPath::new("notes-save");
    let dir = t.join("alpheus");
    save(&dir, FILE, "buy milk").unwrap();
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join(FILE)), 0o600);
    assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "buy milk");
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, [std::ffi::OsString::from(FILE)], "no .notes.txt.<pid> left behind");
}

#[test]
fn an_empty_pad_removes_the_file() {
    let t = TempPath::dir("notes-empty");
    let dir = state_with(&t, b"old");
    save(&dir, FILE, "").unwrap();
    assert!(!dir.join(FILE).exists());
}

#[test]
fn saving_empty_with_no_file_is_ok() {
    let t = TempPath::dir("notes-empty-none");
    assert!(save(&t.join("alpheus"), FILE, "").is_ok());
    let dir = t.join("alpheus");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(save(&dir, FILE, "").is_ok());
}

/// The contract the app keeps: a refused file builds a read only pad, which never turns dirty, so
/// the app never calls `save` and the file stays as it was.
#[test]
fn a_refused_file_is_never_written() {
    let t = TempPath::dir("notes-refused");
    let bytes = vec![0xff_u8, 0xfe, b'x'];
    let dir = state_with(&t, &bytes);
    let Loaded::Refused(why, shown) = load(&dir, FILE) else { panic!("refused") };
    let mut pad = Notes::new(shown, Some(why));
    for c in "typing".chars() {
        pad.key(NoteKey::Char(c));
    }
    assert!(!pad.dirty, "a read only pad stays clean");
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), bytes);
}

#[test]
fn the_save_deadline_exists_only_while_open_and_dirty() {
    let t = Instant::now();
    assert_eq!(save_deadline(true, None), None);
    assert_eq!(save_deadline(false, Some(t)), None);
    assert_eq!(save_deadline(true, Some(t)), Some(t + SAVE_AFTER));
}

/// A planted link named `notes.txt` is replaced, never followed: the decoy it points at keeps its
/// bytes and `notes.txt` becomes a regular file of ours, 0600.
#[test]
fn a_planted_symlink_is_replaced_never_followed() {
    let t = TempPath::dir("notes-symlink");
    let dir = state_with(&t, b"old");
    let decoy = t.join("decoy");
    std::fs::write(&decoy, b"decoy bytes").unwrap();
    std::fs::remove_file(dir.join(FILE)).unwrap();
    std::os::unix::fs::symlink(&decoy, dir.join(FILE)).unwrap();
    save(&dir, FILE, "fresh note").unwrap();
    assert_eq!(std::fs::read(&decoy).unwrap(), b"decoy bytes", "the decoy is untouched");
    let meta = std::fs::symlink_metadata(dir.join(FILE)).unwrap();
    assert!(meta.file_type().is_file(), "notes.txt is a regular file now, not a link");
    assert_eq!(mode(&dir.join(FILE)), 0o600);
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), b"fresh note");
}

/// A state directory holding each `(file, text)`.
fn dir_with(t: &TempPath, files: &[(&str, &str)]) -> PathBuf {
    let dir = t.join("alpheus");
    for (name, text) in files {
        write_private(&dir, name, text.as_bytes()).unwrap();
    }
    dir
}

#[test]
fn each_tab_loads_and_saves_its_own_file() {
    let t = TempPath::dir("notes-tab-file");
    let dir = dir_with(&t, &[(FILE, "one")]);
    save(&dir, "notes-3.txt", "x").unwrap();
    assert_eq!(mode(&dir.join("notes-3.txt")), 0o600);
    assert_eq!(load(&dir, "notes-3.txt"), Loaded::Text("x".to_string()));
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), b"one", "tab 1 untouched");
    assert_eq!(load(&dir, "notes-4.txt"), Loaded::Text(String::new()));
    save(&dir, "notes-3.txt", "").unwrap();
    assert!(!dir.join("notes-3.txt").exists(), "an empty tab is no file");
}

#[test]
fn list_finds_tab_one_and_the_files_present() {
    let t = TempPath::dir("notes-list");
    assert_eq!(list(&t.join("alpheus")), [1], "no directory: tab 1 alone");
    let dir = dir_with(&t, &[("notes-2.txt", "a"), ("notes-5.txt", "b"), ("notes-10.txt", "c"), ("notes-x.txt", "d"), (CLOSED, "e")]);
    std::os::unix::fs::symlink(t.join("elsewhere"), dir.join("notes-7.txt")).unwrap();
    assert_eq!(list(&dir), [1, 2, 5, 7], "a link is a tab (read only); the slot and stray names are not");
}

#[test]
fn first_bytes_reads_at_most_256() {
    let t = TempPath::dir("notes-first");
    let big = "a".repeat(CAP);
    // 1 + 2 * 127 bytes, then half of the 128th scalar at the 256-byte cap.
    let accents = format!("a{}", "é".repeat(200));
    let dir = dir_with(&t, &[("big", &big), ("acc", &accents), ("short", "todo")]);
    assert_eq!(first_bytes(&dir, "big"), Some("a".repeat(256)));
    let acc = first_bytes(&dir, "acc").unwrap();
    assert!(!acc.contains('\u{fffd}'), "a scalar cut by the cap is dropped");
    assert_eq!(acc, format!("a{}", "é".repeat(127)));
    assert_eq!(first_bytes(&dir, "short"), Some("todo".to_string()));
    assert_eq!(first_bytes(&dir, "absent"), Some(String::new()));
    std::fs::write(dir.join("bad"), [b'a', 0xff, b'b']).unwrap();
    assert_eq!(first_bytes(&dir, "bad"), Some("a\u{fffd}b".to_string()));
    std::os::unix::fs::symlink(dir.join("short"), dir.join("link")).unwrap();
    assert_eq!(first_bytes(&dir, "link"), None);
}

#[test]
fn set_aside_moves_to_the_slot() {
    let t = TempPath::dir("notes-aside");
    let dir = dir_with(&t, &[("notes-2.txt", "new"), (CLOSED, "older")]);
    set_aside(&dir, "notes-2.txt").unwrap();
    assert_eq!(std::fs::read(dir.join(CLOSED)).unwrap(), b"new", "an older slot is replaced");
    assert!(!dir.join("notes-2.txt").exists());
    let linked = TempPath::dir("notes-aside-link");
    let dir = dir_with(&linked, &[("notes-2.txt", "keep")]);
    std::os::unix::fs::symlink(linked.join("elsewhere"), dir.join(CLOSED)).unwrap();
    assert!(set_aside(&dir, "notes-2.txt").is_err(), "a slot that is not ours is not replaced");
    assert!(dir.join("notes-2.txt").exists(), "nothing moved");
}

#[test]
fn renumber_stops_at_the_first_failure() {
    let t = TempPath::dir("notes-renumber");
    let dir = dir_with(&t, &[(FILE, "planted"), ("notes-2.txt", "two"), ("notes-3.txt", "three")]);
    assert_eq!(renumber(&dir, &[(2, 1), (3, 2)]), (0, Some(io::ErrorKind::AlreadyExists)));
    assert!(dir.join("notes-2.txt").exists() && dir.join("notes-3.txt").exists(), "nothing moved");
    let u = TempPath::dir("notes-renumber-ok");
    let dir = dir_with(&u, &[("notes-3.txt", "three")]);
    assert_eq!(renumber(&dir, &[(2, 1), (3, 2)]), (2, None), "a tab with no file has nothing to move");
    assert_eq!(std::fs::read(dir.join("notes-2.txt")).unwrap(), b"three");
}

#[test]
fn reopen_never_replaces() {
    let t = TempPath::dir("notes-reopen");
    let dir = dir_with(&t, &[(CLOSED, "back"), ("notes-4.txt", "there")]);
    assert_eq!(reopen(&dir, 4).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert!(dir.join(CLOSED).exists() && dir.join("notes-4.txt").exists());
    reopen(&dir, 5).unwrap();
    assert_eq!(std::fs::read(dir.join("notes-5.txt")).unwrap(), b"back");
    assert_eq!(reopen(&dir, 6).unwrap_err().kind(), io::ErrorKind::NotFound, "no slot");
    assert!(reopen(&dir, 10).is_err(), "no tenth tab");
}

#[test]
fn the_current_tab_reads_back() {
    let t = TempPath::dir("notes-current");
    let dir = t.join("alpheus");
    assert_eq!(read_current(&dir), None, "absent");
    write_current(&dir, 7).unwrap();
    assert_eq!(std::fs::read(dir.join(CURRENT)).unwrap(), b"7\n");
    assert_eq!(read_current(&dir), Some(7));
    for bad in ["0", "12", "x", "", "\n"] {
        write_private(&dir, CURRENT, bad.as_bytes()).unwrap();
        assert_eq!(read_current(&dir), None, "{bad:?}");
    }
    std::fs::remove_file(dir.join(CURRENT)).unwrap();
    std::os::unix::fs::symlink(t.join("elsewhere"), dir.join(CURRENT)).unwrap();
    assert_eq!(read_current(&dir), None, "a link");
    assert!(write_current(&dir, 10).is_err());
}

#[test]
fn pins_round_trip_and_empty_removes_file() {
    let t = TempPath::dir("notes-pins");
    let dir = t.join("alpheus");
    assert!(read_pins(&dir).is_empty());
    write_pins(&dir, &[3, 1, 3, 12]).unwrap();
    assert_eq!(read_pins(&dir), vec![1, 3]);
    write_pins(&dir, &[]).unwrap();
    assert!(read_pins(&dir).is_empty());
    assert!(!dir.join(crate::tabs::files::PINS).exists());
}
