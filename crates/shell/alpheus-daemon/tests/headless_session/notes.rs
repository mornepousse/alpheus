//! The notes pad.

use super::*;

pub(super) fn notes_daemon(name: &str) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    (sway, d)
}

pub(super) fn notes_file(sway: &Sway) -> PathBuf {
    sway.runtime.join("state/alpheus/notes.txt")
}

/// Waits until `path` reads `want` (the save lands a moment after the close line).
pub(super) fn wait_for_text(path: &Path, want: &str) {
    let t = Instant::now();
    loop {
        let got = std::fs::read_to_string(path).unwrap_or_default();
        if got == want {
            return;
        }
        assert!(t.elapsed() < DELAY, "{} reads {got:?}, wanted {want:?}", path.display());
        thread::sleep(Duration::from_millis(20));
    }
}

/// Typed text (a newline included) is on disk after the close, private (file
/// 0600, directory 0700), the log never holds it, and a reopen puts the caret at the end.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_type_close_and_find_the_file() {
    let (sway, d) = notes_daemon("notes-type");
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "buy milk", "-k", "Return", "token qx", "-k", "Escape"]).success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    let file = notes_file(&sway);
    wait_for_text(&file, "buy milk\ntoken qx");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(file.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(d.log().iter().all(|l| !l.contains("milk") && !l.contains("qx")), "the text reached the log: {:?}", d.log());
    // Reopened: the caret is at the end.
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count(NOTES_SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "End", " ok", "-k", "Escape"]).success());
    assert!(d.wait_for_count("notes closed (escape)", 2, DELAY), "{:?}", d.log());
    wait_for_text(&file, "buy milk\ntoken qx ok");
    assert!(d.log().iter().all(|l| !l.contains("milk") && !l.contains("qx")), "{:?}", d.log());
}

/// The pad saves itself once the typing pauses, with the pad still open.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_autosaves_while_open() {
    let (sway, d) = notes_daemon("notes-autosave");
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    let keys = wtype_spawn(&sway, &["-s", "300", "draft", "-s", "4000", "-k", "Escape"]);
    let t = Instant::now();
    while std::fs::read_to_string(notes_file(&sway)).unwrap_or_default() != "draft" {
        assert!(t.elapsed() < Duration::from_millis(3500), "no autosave: {:?}", d.log());
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(d.count("notes closed"), 0, "still open: {:?}", d.log());
    assert!(keys.wait().unwrap().success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    // Past the debounce, the verb closes an open pad.
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count(NOTES_SHOWN, 2, DELAY), "{:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for("notes closed (toggle)", DELAY), "{:?}", d.log());
}

/// Two verbs 50 ms apart open once; a click outside the box closes it and the text is kept.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_toggle_is_debounced_and_a_click_outside_closes() {
    let (sway, d) = notes_daemon("notes-debounce");
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    thread::sleep(Duration::from_millis(50));
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for("notes: toggle debounced", DELAY), "{:?}", d.log());
    assert_eq!(d.count(NOTES_SHOWN), 1, "{:?}", d.log());
    assert_eq!(d.count("notes closed"), 0, "{:?}", d.log());
    // One continuous wtype: its keyboard leaving would close the pad as `focus lost`.
    let keys = wtype_spawn(&sway, &["-s", "300", "kept", "-s", "8000"]);
    thread::sleep(Duration::from_millis(1200));
    sway.click(5, 700, "button1");
    assert!(d.wait_for("notes closed (click outside)", DELAY), "{:?}", d.log());
    wait_for_text(&notes_file(&sway), "kept");
    drop(keys);
}

/// Opening one box closes the other, in both directions.
#[test]
#[ignore = "headless sway (nix develop)"]
fn notes_replaces_the_launcher_and_back() {
    let (sway, d) = notes_daemon("notes-replaces");
    let menu = script(&sway, &["--dmenu"], "a\nb\n");
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert_eq!(menu.join().unwrap().0, 1, "the dmenu client is cancelled");
    assert!(d.wait_for("launcher closed (replaced)", DELAY), "{:?}", d.log());
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(script(&sway, &["--toggle"], "").join().unwrap().0, 0);
    assert!(d.wait_for("notes closed (replaced)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
}

/// A file the pad refuses (too large) opens read only, and is never rewritten.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn a_refused_notes_file_opens_read_only() {
    let sway = Sway::start("notes-refused", 1);
    let file = notes_file(&sway);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::set_permissions(file.parent().unwrap(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let before = vec![b'a'; 70_000];
    std::fs::write(&file, &before).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "x", "-k", "Escape"]).success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("notes: read only (is too large)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(std::fs::read(&file).unwrap(), before, "never rewritten");
}

/// A close whose save fails keeps the text in memory; the next open shows it
/// instead of the file, and its close (no key typed) writes it once the directory accepts it.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_a_failed_close_save_is_kept_for_the_next_open() {
    let sway = Sway::start("notes-unsaved", 1);
    let file = notes_file(&sway);
    let dir = file.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&dir).unwrap();
    // Ours and closed to others (so not refused), but not writable: the save fails.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "kept qz", "-k", "Escape"]).success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("notes: not saved (PermissionDenied)", DELAY), "{:?}", d.log());
    assert!(!file.exists());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count(NOTES_SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for_count("notes closed (escape)", 2, DELAY), "{:?}", d.log());
    wait_for_text(&file, "kept qz");
    assert!(d.log().iter().all(|l| !l.contains("qz")), "the text reached the log: {:?}", d.log());
}

/// A pad whose close save fails on `kept qz`: the directory is closed to writing, so the kept text
/// waits in memory. Returns the sandbox, the daemon and the file's directory (still 0o500).
fn notes_failed_close(name: &str, existing: Option<&[u8]>) -> (Sway, Daemon, PathBuf) {
    let sway = Sway::start(name, 1);
    let file = notes_file(&sway);
    let dir = file.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    if let Some(bytes) = existing {
        std::fs::write(&file, bytes).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "kept qz", "-k", "Escape"]).success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("notes: not saved (PermissionDenied)", DELAY), "{:?}", d.log());
    (sway, d, dir)
}

/// Reopens the pad and closes it at once (no key typed); returns once it is closed again.
fn notes_reopen_and_close(sway: &Sway, d: &Daemon) {
    assert_eq!(script(sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count(NOTES_SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for_count("notes closed (escape)", 2, DELAY), "{:?}", d.log());
}

/// I-1: the file was written elsewhere after a failed close save: the reopen shows the file, the
/// kept text is dropped unwritten (the file on disk wins), the log names no text.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_a_kept_text_never_overwrites_a_newer_file() {
    let (sway, d, dir) = notes_failed_close("notes-kept-newer", None);
    let file = notes_file(&sway);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(&file, "newer zq").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    notes_reopen_and_close(&sway, &d);
    assert!(d.wait_for("notes: kept edit dropped (the file changed)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "newer zq", "never overwritten: {:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("qz") && !l.contains("zq")), "text in the log: {:?}", d.log());
}

/// I-1: a newer file the pad refuses (tabs) is shown read only and never rewritten by the kept text.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_a_kept_text_never_overwrites_a_newer_refused_file() {
    let (sway, d, dir) = notes_failed_close("notes-kept-refused", None);
    let file = notes_file(&sway);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let theirs = b"a\tb zq".to_vec();
    std::fs::write(&file, &theirs).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    notes_reopen_and_close(&sway, &d);
    assert!(d.wait_for("notes: read only (", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(std::fs::read(&file).unwrap(), theirs, "never rewritten: {:?}", d.log());
}

/// I-1, the other side: a file the pad itself saved earlier (the fingerprint follows a successful
/// save) is not "changed": the later failed close's text is still the one reopened and written.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_a_kept_text_after_an_own_save_is_still_kept() {
    let sway = Sway::start("notes-kept-own-save", 1);
    let file = notes_file(&sway);
    let dir = file.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    // "one" is autosaved 2 s after the edit; the directory closes in between, then "two" and Escape.
    let keys = wtype_spawn(&sway, &["-s", "300", "one", "-s", "3500", "two", "-s", "300", "-k", "Escape"]);
    wait_for_text(&file, "one");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    assert!(d.wait_for("notes closed (escape)", DELAY * 2), "{:?}", d.log());
    assert!(d.wait_for("notes: not saved (PermissionDenied)", DELAY), "{:?}", d.log());
    drop(keys);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    notes_reopen_and_close(&sway, &d);
    wait_for_text(&file, "onetwo");
    assert_eq!(d.count("kept edit dropped"), 0, "{:?}", d.log());
}

/// A SIGTERM before the autosave (an edit younger than 2 s) still writes the pad: the
/// daemon's shutdown closes it, and every close saves.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_sigterm_saves_an_edit_younger_than_the_autosave() {
    let (sway, mut d) = notes_daemon("notes-sigterm");
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    // One wtype that stays: its keyboard leaving would close (and save) the pad as `focus lost`.
    let keys = wtype_spawn(&sway, &["-s", "300", "late qz", "-s", "8000"]);
    // Under the 2 s autosave (the edit starts ~0.3 s in), with room for a slow harness.
    thread::sleep(Duration::from_millis(1500));
    assert!(!notes_file(&sway).exists(), "not autosaved yet (the edit is younger than 2 s)");
    assert_eq!(d.count("notes closed"), 0, "still open: {:?}", d.log());
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_millis(1500)), Some(0), "clean exit: {:?}", d.log());
    drop(keys);
    assert_eq!(std::fs::read_to_string(notes_file(&sway)).unwrap_or_default(), "late qz", "{:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("qz")), "the text reached the log: {:?}", d.log());
}

/// Ctrl+V pastes the seat's selection (a fictional text served by `wl-copy` on
/// THIS sway only, through the harness helper) and the log never holds it.
#[test]
#[ignore = "headless sway, wtype and wl-clipboard (nix develop)"]
fn notes_paste_from_the_selection() {
    let (sway, d) = notes_daemon("notes-paste");
    let _selection = wl_copy(&sway, "pasted zq", None, false);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-M", "ctrl", "v", "-m", "ctrl", "-s", "500", "-k", "Escape"]).success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    wait_for_text(&notes_file(&sway), "pasted zq");
    assert!(d.log().iter().all(|l| !l.contains("pasted") && !l.contains("zq")), "the clipboard reached the log: {:?}", d.log());
}

/// A selection with no text type (an image) pastes nothing: the pad stays
/// unedited, so no file is written.
#[test]
#[ignore = "headless sway, wtype and wl-clipboard (nix develop)"]
fn notes_paste_ignores_a_selection_without_text() {
    let (sway, d) = notes_daemon("notes-paste-image");
    let _selection = wl_copy(&sway, "not text 77", Some("image/png"), false);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-M", "ctrl", "v", "-m", "ctrl", "-s", "500", "-k", "Escape"]).success());
    assert!(d.wait_for("notes closed (escape)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert!(!notes_file(&sway).exists(), "nothing was pasted, so nothing is saved");
}
