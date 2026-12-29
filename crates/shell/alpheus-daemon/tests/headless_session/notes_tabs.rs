//! The notepad's tabs: new, switch, reopen, close and the tab remembered, on the harness's sway.
//!
//! wtype uploads its own keymap, so its raw codes are not evdev positions: Alt+digit cannot be
//! pressed here (the unit tests of `keys.rs` cover it).

use super::notes::{notes_daemon, notes_file, wait_for_text};
use super::*;

/// The state directory's file `name`.
fn tab_file(sway: &Sway, name: &str) -> PathBuf {
    notes_file(sway).with_file_name(name)
}

/// A state directory (0700) holding `files` (0600).
fn seed(sway: &Sway, files: &[(&str, &str)]) {
    let dir = tab_file(sway, "");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    for (name, text) in files {
        let file = dir.join(name);
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}

const CTRL_T: &[&str] = &["-M", "ctrl", "t", "-m", "ctrl"];
const CTRL_W: &[&str] = &["-M", "ctrl", "w", "-m", "ctrl"];
const ESC: &[&str] = &["-k", "Escape"];
const CTRL_TAB: &[&str] = &["-M", "ctrl", "-k", "Tab", "-m", "ctrl"];
const CTRL_SHIFT_T: &[&str] = &["-M", "ctrl", "-M", "shift", "t", "-m", "shift", "-m", "ctrl"];

/// The pad of one daemon, opened and closed in turn: counts the opens so each wait is for the next.
/// A session is ONE wtype process (the seat's keyboard is wtype's own virtual one, gone when it
/// exits: the pad would close on its focus loss), the steps a delay apart, ending with Escape.
struct Pad<'a> {
    sway: &'a Sway,
    d: &'a Daemon,
    opened: usize,
}

impl<'a> Pad<'a> {
    fn new(sway: &'a Sway, d: &'a Daemon) -> Pad<'a> {
        Pad { sway, d, opened: 0 }
    }

    /// Opens the pad, plays `steps`, presses Escape and waits for the close.
    fn session(&mut self, steps: &[&[&str]]) {
        assert_eq!(script(self.sway, &["--notes"], "").join().unwrap().0, 0);
        self.opened += 1;
        assert!(self.d.wait_for_count(NOTES_SHOWN, self.opened, DELAY), "{:?}", self.d.log());
        let mut args = vec!["-s", "300"];
        for step in steps {
            args.extend_from_slice(step);
            args.extend_from_slice(&["-s", "300"]);
        }
        args.extend_from_slice(&["-k", "Escape"]);
        assert!(wtype(self.sway, &args).success());
        assert!(self.d.wait_for_count("notes closed (escape)", self.opened, DELAY), "{:?}", self.d.log());
    }
}

/// No log line holds a typed fixture.
fn log_holds_none_of(d: &Daemon, fixtures: &[&str]) {
    for line in d.log() {
        assert!(fixtures.iter().all(|f| !line.contains(f)), "a fixture reached the log: {line}");
    }
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_tabs_new_switch_and_reopen_on_last() {
    let (sway, d) = notes_daemon("notes-tabs-new");
    let mut pad = Pad::new(&sway, &d);
    pad.session(&[&["first qa"], CTRL_T, &["second qb"]]);
    wait_for_text(&notes_file(&sway), "first qa");
    wait_for_text(&tab_file(&sway, "notes-2.txt"), "second qb");
    wait_for_text(&tab_file(&sway, "notes-tab"), "2\n");
    // Reopened on tab 2.
    pad.session(&[&[" more"]]);
    wait_for_text(&tab_file(&sway, "notes-2.txt"), "second qb more");
    // Ctrl+Tab from the last tab wraps to the first.
    pad.session(&[CTRL_TAB, &["!"]]);
    wait_for_text(&notes_file(&sway), "first qa!");
    wait_for_text(&tab_file(&sway, "notes-tab"), "1\n");
    log_holds_none_of(&d, &["qa", "qb", "first", "second"]);
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_tabs_close_asks_and_sets_aside() {
    let (sway, d) = notes_daemon("notes-tabs-close");
    seed(&sway, &[("notes.txt", "one qc"), ("notes-2.txt", "two qd"), ("notes-tab", "2\n")]);
    let mut pad = Pad::new(&sway, &d);
    // The question, then any other key keeps the tab and types; asked again, Esc answers no (and
    // leaves the pad open, so a second Esc closes it).
    pad.session(&[CTRL_W, &["z"], CTRL_W, ESC]);
    wait_for_text(&tab_file(&sway, "notes-2.txt"), "two qdz");
    assert!(!tab_file(&sway, "notes-closed.txt").exists(), "another key answered no");
    // A key the pad does not map (F5) answers no too.
    pad.session(&[CTRL_W, &["-k", "F5"], CTRL_W, ESC]);
    assert!(tab_file(&sway, "notes-2.txt").exists(), "an unmapped key answered no");
    assert!(!tab_file(&sway, "notes-closed.txt").exists());
    // Asked and answered.
    pad.session(&[CTRL_W, CTRL_W]);
    wait_for_text(&tab_file(&sway, "notes-closed.txt"), "two qdz");
    wait_for_text(&notes_file(&sway), "one qc");
    wait_for_text(&tab_file(&sway, "notes-tab"), "1\n");
    assert!(!tab_file(&sway, "notes-2.txt").exists());
    // Ctrl+Shift+T brings it back as a tab.
    pad.session(&[CTRL_SHIFT_T]);
    wait_for_text(&tab_file(&sway, "notes-2.txt"), "two qdz");
    assert!(!tab_file(&sway, "notes-closed.txt").exists());
    log_holds_none_of(&d, &["qc", "qd", "two", "one"]);
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_tabs_close_renumbers_files() {
    let (sway, d) = notes_daemon("notes-tabs-renumber");
    seed(&sway, &[("notes.txt", "a qe"), ("notes-2.txt", "b qf"), ("notes-3.txt", "c qg")]);
    let mut pad = Pad::new(&sway, &d);
    pad.session(&[CTRL_W, CTRL_W]);
    wait_for_text(&tab_file(&sway, "notes-closed.txt"), "a qe");
    wait_for_text(&notes_file(&sway), "b qf");
    wait_for_text(&tab_file(&sway, "notes-2.txt"), "c qg");
    assert!(!tab_file(&sway, "notes-3.txt").exists());
    log_holds_none_of(&d, &["qe", "qf", "qg"]);
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_tabs_refused_file_stays_and_is_not_renamed() {
    let (sway, d) = notes_daemon("notes-tabs-refused");
    seed(&sway, &[("notes.txt", "a qh"), ("notes-3.txt", "c qi")]);
    let outside = sway.runtime.join("outside.txt");
    std::fs::write(&outside, "o qj").unwrap();
    std::os::unix::fs::symlink(&outside, tab_file(&sway, "notes-2.txt")).unwrap();
    let mut pad = Pad::new(&sway, &d);
    // Tab 1 closed, then the read-only tab 2, which is never closed.
    pad.session(&[CTRL_W, CTRL_W, CTRL_TAB, CTRL_W, CTRL_W]);
    wait_for_text(&tab_file(&sway, "notes-closed.txt"), "a qh");
    assert!(!notes_file(&sway).exists());
    assert!(std::fs::symlink_metadata(tab_file(&sway, "notes-2.txt")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "o qj");
    wait_for_text(&tab_file(&sway, "notes-3.txt"), "c qi");
    assert!(d.wait_for("notes: read only (", DELAY), "{:?}", d.log());
    log_holds_none_of(&d, &["qh", "qi", "qj"]);
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn notes_tabs_failed_save_refuses_the_switch() {
    let (sway, d) = notes_daemon("notes-tabs-failed");
    seed(&sway, &[("notes.txt", "a"), ("notes-2.txt", "b")]);
    let dir = tab_file(&sway, "");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let mut pad = Pad::new(&sway, &d);
    // The switch is refused: the next text lands on tab 1, and the close cannot save it either.
    pad.session(&[&["x"], CTRL_TAB, &["y"]]);
    assert!(d.wait_for("notes: not saved (PermissionDenied)", DELAY), "{:?}", d.log());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    pad.session(&[]);
    wait_for_text(&notes_file(&sway), "axy");
    wait_for_text(&tab_file(&sway, "notes-2.txt"), "b");
}
