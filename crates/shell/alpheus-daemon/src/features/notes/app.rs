//! The pad as one feature of the `App`: the toggle and its guard.
//!
//! It also has the key outcomes, the autosave timer and the copy command.
//!
//! Never: log the note, or let a pad error close the bar.
//! See: docs/features/notes.md

use crate::shell::debounce::toggle_is_debounced;
use crate::shell::overlay::CloseReason;
use crate::wayland::App;
use alpheus_bar::launch::run;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::scope::has_program;
use alpheus_common::paths;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_notes::disk::append::AppendError;
use alpheus_notes::disk::store;
use alpheus_notes::disk::switch;
use alpheus_notes::edit::keys::{self, NoteKey};
use alpheus_notes::edit::notes_outcome::NotesOutcome;
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_surface::keys::mods::Mods;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::seat::keyboard::KeyEvent;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::surface::OpenNotes;
use alpheus_notes::disk::fingerprint::Fingerprint;
#[cfg(test)]
use alpheus_notes::disk::keep::{KEPT_DROPPED, opening_model};
use alpheus_notes::disk::keep::{Kept, after_save, kept_after_close, wants_save};
#[cfg(test)]
use alpheus_notes::{disk::store::Loaded, edit::notes::Notes};

/// The pad's state on the App: the pad while open (None at rest: nothing of it resident), its save
/// timer, and the text a close could not write, kept for the next open; lost if the daemon
/// stops before then.
pub(crate) struct NotesApp {
    pub(super) open: Option<OpenNotes>,
    pub(super) timer: DeadlineTimer,
    pub(super) unsaved: Option<Kept>,
}

impl NotesApp {
    pub(crate) fn new() -> NotesApp {
        NotesApp { open: None, timer: DeadlineTimer::default(), unsaved: None }
    }

    /// Whether the save's timer is armed.
    #[cfg(test)]
    pub(super) fn is_armed(&self) -> bool {
        self.timer.is_armed()
    }

    /// A key: translated with the compositor's modifiers, applied, the save's clock started at the
    /// first edit; a held Copy, Cut, Paste or Escape does not repeat. What the glue does next is the
    /// answer (`App::notes_outcome`); nothing when the pad is closed.
    pub(crate) fn key(&mut self, event: KeyEvent, repeat: bool, mods: Mods) -> NotesOutcome {
        let Some(open) = self.open.as_mut() else { return NotesOutcome::Nothing };
        let Some(key) = keys::translate(event.keysym, event.utf8.as_deref(), mods, event.raw_code) else {
            // A key the pad does not map answers the close question `no`; a modifier alone is half a chord.
            let cancelled = !event.keysym.is_modifier_key() && open.model.cancel_confirm();
            return if cancelled { NotesOutcome::Redraw } else { NotesOutcome::Nothing };
        };
        if repeat && repeat_ignored(key) {
            return NotesOutcome::Nothing;
        }
        let outcome = open.model.key_with_tabs(key, open.tabs.list(), open.tabs.current_pinned());
        open.stamp_dirty();
        outcome
    }

    /// Writes the pad if it is edited and may be written; a failure is one log line and `not
    /// saved`, tried again after the next edit or at the close.
    pub(super) fn save(&mut self) {
        let Some(open) = self.open.as_mut() else { return };
        if !wants_save(&open.model) {
            return;
        }
        // Stamped again by the next edit, either way: a failure must not re-arm at once.
        open.dirty_since = None;
        let file = open.tabs.current_file();
        let result = store::save(&paths::state_dir(), file, open.model.pad.text());
        if let Err(e) = &result {
            log(&format!("notes: not saved ({:?})", e.kind()));
        }
        after_save(&mut open.model, &result);
        if result.is_ok() {
            open.seen = Fingerprint::of(&paths::state_dir(), file);
        }
    }

    /// The save timer: armed `SAVE_AFTER` after the first unsaved edit, only while the pad is open.
    pub(crate) fn sync_timer(&mut self, handle: Option<&LoopHandle<'static, App>>) {
        let deadline = store::save_deadline(self.open.is_some(), self.open.as_ref().and_then(|o| o.dirty_since));
        self.timer.sync_opt(handle, deadline, notes_save_fire);
    }

    /// The pending read ended by itself: forget its token (the loop removes the source on return).
    pub(super) fn paste_finished(&mut self) {
        if let Some(open) = self.open.as_mut() {
            open.paste = None;
        }
    }
}

impl Default for NotesApp {
    fn default() -> NotesApp {
        NotesApp::new()
    }
}

/// What `--notes-append` answers on a refusal: the leaf's message, with the I/O error's word added
/// here (the leaf names no log, `guardrails_notes.rs`).
fn append_refusal(err: &AppendError) -> String {
    match err {
        AppendError::Io(kind) => format!("notes not saved ({})", alpheus_base::log::kind_word(*kind)),
        other => other.message(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotesAction {
    Open,
    Close,
    Nothing,
}

/// What the verb does: closed → open; open within the debounce (`shell/debounce.rs`) of its own open → nothing
/// (Hyprland re-fires a press bind); open past it → close.
pub(super) fn decide(open: bool, since_open: Duration) -> NotesAction {
    if !open {
        NotesAction::Open
    } else if toggle_is_debounced(since_open) {
        NotesAction::Nothing
    } else {
        NotesAction::Close
    }
}

/// The copy program's failure, in the launcher's words: the program, never the text.
pub(super) fn copy_failure(prog: &str, e: &ExecError) -> String {
    run::failure(prog, e.clone())
}

/// Hands `text` to the `copy` command (launcher.toml) on its standard input, never its argv; a
/// program missing from `path_dirs` is said without running anything.
pub(super) fn copy_call(copy: Option<&Argv>, path_dirs: &[PathBuf], exec: &dyn Executor, text: &str) -> Result<(), String> {
    let command = copy.ok_or_else(|| "copy: no program configured".to_string())?;
    let prog = command.program();
    if !has_program(path_dirs, prog) {
        return Err(copy_failure(prog, &ExecError::NotFound));
    }
    command.with(|prog, args| exec.spawn_with_input(prog, args, &[text.as_bytes()])).map_err(|e| copy_failure(prog, &e))
}

/// A held key repeats moves and edits, never a copy, a cut, a paste or the close (P8): each repeat
/// would start another copy program or reopen the clipboard.
pub(super) fn repeat_ignored(key: NoteKey) -> bool {
    matches!(
        key,
        NoteKey::Copy
            | NoteKey::Cut
            | NoteKey::Paste
            | NoteKey::Undo
            | NoteKey::Redo
            | NoteKey::SortChecked
            | NoteKey::EvalMath
            | NoteKey::ToggleFold
            | NoteKey::FollowLink
            | NoteKey::ToggleSidebar
            | NoteKey::GlobalSearch
            | NoteKey::PinTab
            | NoteKey::ActionMenu
            | NoteKey::Find
            | NoteKey::Escape
            | NoteKey::Tick
            | NoteKey::NewTab
            | NoteKey::CloseTab
            | NoteKey::ReopenTab
            | NoteKey::Jump(_)
    )
}

/// Runs `f`, catching a panic: logs `"notes error in <what>"` — never the panic's message, which can
/// embed the note's text (P9) — and returns None.
fn guarded_with<R>(what: &str, f: impl FnOnce() -> R, log: &mut dyn FnMut(&str)) -> Option<R> {
    if let Ok(r) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Some(r)
    } else {
        log(&format!("notes error in {what}"));
        None
    }
}

/// The save timer fired (calloop callback; its source is dropped): the pad saved, the timer
/// followed, the title row's word redrawn.
fn notes_save_fire(app: &mut App, _now: Instant) {
    app.notes.timer.fired();
    app.notes_guarded("save", |app| {
        app.notes.save();
        app.notes.sync_timer(app.loop_handle.as_ref());
        // The title row's word: `saved` or `not saved`.
        app.notes_redraw();
    });
}

impl App {
    /// `alpheus-launch --notes` and `--notes-append` (`shell/socket/glue/mod.rs`,
    /// `watch_connection`): toggles the pad or appends to the active tab.
    pub(crate) fn notes_verb(&mut self, qh: &QueueHandle<App>, request: &Request) -> Reply {
        match request {
            Request::Notes => {
                let requested_at = Instant::now();
                self.notes_guarded("verb", |app| app.notes_toggle(qh, requested_at));
                Reply::Done
            }
            Request::NotesAppend(text) => {
                self.notes_guarded("append", |app| app.notes_append(text)).unwrap_or_else(|| Reply::Error("notes append failed".into()))
            }
            _ => Reply::Done,
        }
    }

    /// Appends `raw` to the active tab: if the pad is open, updates it in place, saves immediately
    /// and redraws; if closed (with no unsaved recovery buffer), appends directly on disk.
    pub(crate) fn notes_append(&mut self, raw: &str) -> Reply {
        if let Some(open) = self.notes.open.as_mut() {
            if let Err(err) = open.model.append(raw) {
                log("notes: append refused");
                return Reply::Error(err.message());
            }
            let file = open.tabs.current_file();
            let result = store::save(&paths::state_dir(), file, open.model.pad.text());
            if let Err(e) = &result {
                log(&format!("notes: not saved ({:?})", e.kind()));
            }
            after_save(&mut open.model, &result);
            open.dirty_since = None;
            if result.is_ok() {
                open.seen = Fingerprint::of(&paths::state_dir(), file);
                log("notes: appended");
            }
            self.notes.sync_timer(self.loop_handle.as_ref());
            self.notes_redraw();
            return match result {
                Ok(()) => Reply::Done,
                Err(e) => Reply::Error(append_refusal(&AppendError::Io(e.kind()))),
            };
        }
        if self.notes.unsaved.is_some() {
            log("notes: append refused (unsaved)");
            return Reply::Error("notes has unsaved edits; open --notes first".into());
        }
        match alpheus_notes::disk::append::append_to_active(&paths::state_dir(), raw) {
            Ok(()) => {
                log("notes: appended");
                Reply::Done
            }
            Err(err) => {
                log("notes: append refused");
                Reply::Error(append_refusal(&err))
            }
        }
    }

    /// The verb: open, close, or nothing within the debounce.
    pub(super) fn notes_toggle(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let since = self.notes.open.as_ref().map(|o| o.requested_at.elapsed());
        match decide(since.is_some(), since.unwrap_or_default()) {
            NotesAction::Open => self.notes_open(qh, requested_at),
            NotesAction::Close => self.notes_close(CloseReason::Toggle),
            NotesAction::Nothing => log("notes: toggle debounced"),
        }
    }

    /// Runs a pad entry point; a panic saves what was typed and closes the pad, the
    /// bar goes on.
    pub(crate) fn notes_guarded<R>(&mut self, what: &str, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        let r = guarded_with(what, || f(self), &mut |m| log(m));
        if r.is_none() {
            self.notes_fail();
        }
        r
    }

    /// After a panic: the text saved if edited (itself guarded), the pad dropped (guarded too), the
    /// timer disarmed and the keyboard released once the pad is out (it is wanted while `Some`).
    fn notes_fail(&mut self) {
        let open = self.notes.open.take();
        self.popup.host_mut().touch();
        let was_open = open.is_some();
        if let Some(open) = open {
            let kept = guarded_with(
                "close",
                move || {
                    let mut kept = None;
                    if wants_save(&open.model)
                        && let Err(e) = store::save(&paths::state_dir(), open.tabs.current_file(), open.model.pad.text())
                    {
                        log(&format!("notes: not saved ({:?})", e.kind()));
                        kept = kept_after_close(&open.model, open.seen, open.tabs.current_number());
                    }
                    drop(open);
                    kept
                },
                &mut |m| log(m),
            );
            self.notes.unsaved = kept.flatten();
        }
        self.notes.sync_timer(self.loop_handle.as_ref());
        if !was_open {
            return;
        }
        log("notes closed (error)");
        alpheus_paint::memory::release_memory();
    }

    /// Saves (if edited), drops everything, disarms the timer, gives the keyboard back.
    pub(crate) fn notes_close(&mut self, reason: CloseReason) {
        if self.notes.open.is_none() {
            return;
        }
        // Before anything is dropped: every close saves; what it could not write waits for the next
        // open.
        self.notes.save();
        let open = self.notes.open.take();
        self.popup.host_mut().touch();
        if let Some(o) = open.as_ref() {
            switch::remember(&o.tabs, o.tab_read, &paths::state_dir());
        }
        self.notes.unsaved = open.as_ref().and_then(|o| kept_after_close(&o.model, o.seen, o.tabs.current_number()));
        drop(open);
        self.notes.sync_timer(self.loop_handle.as_ref());
        log(&format!("notes closed ({})", reason.text()));
        // The pad's text, its pool and buffers: give the freed pages back.
        alpheus_paint::memory::release_memory();
    }

    /// Whether the pad is open. Stays here: the capture overlays and the launcher ask it too.
    pub(crate) fn notes_is_open(&self) -> bool {
        self.notes.open.is_some()
    }

    /// Applies what a key (or the copy's result) asked.
    pub(crate) fn notes_outcome(&mut self, o: NotesOutcome) {
        match o {
            NotesOutcome::Redraw => self.notes_redraw(),
            NotesOutcome::Close => self.notes_close(CloseReason::Escape),
            NotesOutcome::Copy { text, cut } => {
                let App { notes, exec, .. } = self;
                let Some(open) = notes.open.as_mut() else { return };
                let result = copy_call(open.copy.as_ref(), &open.path_dirs, exec.as_ref(), &text);
                let out = open.model.after_copy(cut, result);
                open.stamp_dirty();
                self.notes.sync_timer(self.loop_handle.as_ref());
                self.notes_outcome(out);
            }
            NotesOutcome::Paste => self.notes_paste(),
            NotesOutcome::Tabs(m) => {
                if let Some(open) = self.notes.open.as_mut() {
                    open.tab_move(m, &paths::state_dir());
                }
                self.notes.sync_timer(self.loop_handle.as_ref());
                self.notes_redraw();
            }
            NotesOutcome::Sidebar { open: want_open, .. } => {
                if let Some(open) = self.notes.open.as_mut() {
                    open.sync_sidebar(want_open, &paths::state_dir());
                }
                self.notes.resize(&mut self.fonts, &self.roles, self.bar.config.height);
            }
            NotesOutcome::FollowLink(target) => {
                if let Some(open) = self.notes.open.as_mut() {
                    open.follow_link(&target, &paths::state_dir());
                }
                self.notes.sync_timer(self.loop_handle.as_ref());
                self.notes_redraw();
            }
            NotesOutcome::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_base::files::testing::TempDir;
    use alpheus_common::exec::fake::FakeExecutor;
    use alpheus_notes::tabs::files::FIRST as FILE;

    #[test]
    fn decide_opens_closes_and_debounces() {
        assert_eq!(decide(false, Duration::ZERO), NotesAction::Open);
        assert_eq!(decide(false, Duration::from_secs(60)), NotesAction::Open, "closed: open, whatever the time");
        assert_eq!(decide(true, Duration::from_millis(10)), NotesAction::Nothing, "Hyprland's second press");
        assert_eq!(decide(true, Duration::from_millis(250)), NotesAction::Close);
    }

    #[test]
    fn copy_failure_names_the_program_only() {
        assert_eq!(copy_failure("wl-copy", &ExecError::NotFound), "wl-copy: program not found");
        assert_eq!(copy_failure("wl-copy", &ExecError::Timeout), "wl-copy: timed out");
        assert_eq!(copy_failure("xclip", &ExecError::Io("broken pipe".into())), "xclip: broken pipe");
    }

    fn stub(name: &str, programs: &[&str]) -> TempDir {
        use std::os::unix::fs::PermissionsExt;
        let d = TempDir::new(&format!("notes-{name}"));
        for p in programs {
            std::fs::write(d.join(p), "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(d.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        d
    }

    #[test]
    fn copy_puts_the_selection_on_stdin_only() {
        let bin = stub("copy-stdin", &["wl-copy"]);
        let dirs = [bin.to_path_buf()];
        let fake = FakeExecutor::new();
        fake.ok("wl-copy", "");
        let copy = Argv::fixed(&["wl-copy"]);
        assert_eq!(copy_call(Some(&copy), &dirs, &fake, "token 1234"), Ok(()));
        assert_eq!(fake.calls(), ["wl-copy"], "one call, no argument");
        assert_eq!(fake.inputs(), [("wl-copy".to_string(), b"token 1234".to_vec())]);

        let fake = FakeExecutor::new();
        assert_eq!(copy_call(None, &dirs, &fake, "token 1234"), Err("copy: no program configured".to_string()));
        let empty = stub("copy-none", &[]);
        let err = copy_call(Some(&copy), &[empty.to_path_buf()], &fake, "token 1234").unwrap_err();
        assert_eq!(err, "wl-copy: program not found");
        assert!(!err.contains("token"), "never the text: {err}");
        assert!(fake.calls().is_empty(), "nothing run for a missing program or no command");
    }

    #[test]
    fn repeats_never_copy_paste_or_close() {
        for k in [
            NoteKey::Copy,
            NoteKey::Cut,
            NoteKey::Paste,
            NoteKey::Undo,
            NoteKey::Redo,
            NoteKey::Find,
            NoteKey::SortChecked,
            NoteKey::EvalMath,
            NoteKey::ToggleFold,
            NoteKey::FollowLink,
            NoteKey::ToggleSidebar,
            NoteKey::GlobalSearch,
            NoteKey::PinTab,
            NoteKey::ActionMenu,
            NoteKey::Escape,
            NoteKey::Tick,
        ] {
            assert!(repeat_ignored(k), "{k:?}");
        }
        for k in [NoteKey::Char('a'), NoteKey::Backspace, NoteKey::Enter, NoteKey::SelectAll, NoteKey::FindNext, NoteKey::FindPrev] {
            assert!(!repeat_ignored(k), "{k:?} repeats");
        }
    }

    #[test]
    fn repeats_never_open_close_reopen_or_jump() {
        for k in [NoteKey::NewTab, NoteKey::CloseTab, NoteKey::ReopenTab, NoteKey::Jump(2)] {
            assert!(repeat_ignored(k), "{k:?}");
        }
        for k in [NoteKey::NextTab, NoteKey::PrevTab] {
            assert!(!repeat_ignored(k), "{k:?} repeats");
        }
    }

    #[test]
    fn a_failed_save_stays_edited_so_the_close_saves_again() {
        let mut n = Notes::new(String::new(), None);
        assert!(!wants_save(&n), "nothing typed: nothing to write");
        n.key(NoteKey::Char('a'));
        assert!(wants_save(&n));
        after_save(&mut n, &Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
        assert!(n.save_failed && n.dirty, "not saved, still edited");
        assert!(wants_save(&n), "the close (or shutdown) writes it again");
        assert_eq!(n.status(), "not saved");
        after_save(&mut n, &Ok(()));
        assert!(!n.dirty && !n.save_failed && !wants_save(&n));
        assert_eq!(n.status(), "saved");
        let ro = Notes::new(String::new(), Some(alpheus_notes::edit::refusal::Refusal::NotOurs));
        assert!(!wants_save(&ro), "a refused file is never written");
        // The model refuses edits itself; this is the second layer, so force `dirty`.
        let mut ro = ro;
        ro.dirty = true;
        assert!(!wants_save(&ro), "an edited read-only pad is still never written");
    }

    fn failed(text: &str) -> Notes {
        let mut n = Notes::new(String::new(), None);
        for c in text.chars() {
            n.key(NoteKey::Char(c));
        }
        after_save(&mut n, &Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
        n
    }

    /// A close whose save failed keeps the text; the next open shows it (`not saved`, still
    /// edited so the next close or edit writes it) while the file is as the pad last saw it, without
    /// reading the file; a close that saved keeps nothing.
    #[test]
    fn a_failed_close_save_keeps_the_text_for_the_next_open() {
        use alpheus_notes::edit::refusal::Refusal;
        let seen = Fingerprint(Some((1, 2, 3, 4, 5)));
        let mut n = failed("a");
        let kept = kept_after_close(&n, seen, 1).expect("kept");
        assert_eq!((kept.text.as_str(), kept.number), ("a", 1));
        assert_eq!(kept_after_close(&n, seen, 4).map(|k| k.number), Some(4), "the kept text knows its tab");
        let reopened = opening_model(Some(&kept), 1, seen, FILE, || panic!("the file is not read while text is kept"));
        assert_eq!(reopened.pad.text(), "a");
        assert_eq!(reopened.status(), "not saved");
        assert!(wants_save(&reopened), "the next close writes it again");
        assert_eq!(reopened.message(), None, "an unchanged file: nothing to say");
        let other = opening_model(Some(&kept), 2, seen, FILE, || Loaded::Text("file".into()));
        assert_eq!(other.pad.text(), "file", "a kept text of tab 1 never opens tab 2");

        after_save(&mut n, &Ok(()));
        assert!(kept_after_close(&n, seen, 1).is_none(), "saved: nothing kept");
        assert!(kept_after_close(&Notes::new("x".into(), None), seen, 1).is_none(), "never edited: nothing kept");

        let from_file = opening_model(None, 1, seen, FILE, || Loaded::Text("file".into()));
        assert_eq!((from_file.pad.text(), from_file.status()), ("file", "saved"));
        let refused = opening_model(None, 1, seen, FILE, || Loaded::Refused(Refusal::TooLarge, "start".into()));
        assert_eq!((refused.pad.text(), refused.read_only), ("start", Some(Refusal::TooLarge)));
    }

    /// I-1: the file changed since the pad last saw it (written elsewhere, replaced, removed, now
    /// refused): the file wins, the kept text is not opened (so never written over it) and the help
    /// row says so in fixed words.
    #[test]
    fn a_file_that_changed_wins_over_the_kept_text() {
        use alpheus_notes::edit::refusal::Refusal;
        let seen = Fingerprint(Some((1, 2, 3, 4, 5)));
        let kept = kept_after_close(&failed("kept qz"), seen, 1).unwrap();
        for now in
            [Fingerprint(Some((1, 2, 3, 4, 6))), Fingerprint(Some((1, 9, 3, 4, 5))), Fingerprint(Some((1, 2, 3, 5, 5))), Fingerprint(None)]
        {
            let m = opening_model(Some(&kept), 1, now, FILE, || Loaded::Text("newer".into()));
            assert_eq!((m.pad.text(), m.status()), ("newer", "saved"), "{now:?}");
            assert!(!wants_save(&m), "the kept text is never written");
            assert_eq!(m.message(), Some(KEPT_DROPPED));
            assert!(!KEPT_DROPPED.contains("qz"));
        }
        let refused =
            opening_model(Some(&kept), 1, Fingerprint(Some((9, 9, 9, 9, 9))), FILE, || Loaded::Refused(Refusal::NotClean, "shown".into()));
        assert_eq!((refused.pad.text(), refused.read_only), ("shown", Some(Refusal::NotClean)));
        assert!(!wants_save(&refused), "a refused newer file is never rewritten");
        assert_eq!(refused.message(), Some(KEPT_DROPPED));
        let large = opening_model(Some(&kept), 1, Fingerprint(None), FILE, || Loaded::Refused(Refusal::TooLarge, "start".into()));
        assert!(!wants_save(&large) && large.read_only == Some(Refusal::TooLarge));
    }

    #[test]
    fn the_fingerprint_follows_the_file() {
        let d = TempDir::new("notes-fingerprint");
        let absent = Fingerprint::of(&d, FILE);
        assert_eq!(absent, Fingerprint(None));
        std::fs::write(d.join(FILE), "one").unwrap();
        let one = Fingerprint::of(&d, FILE);
        assert_ne!(one, absent);
        assert_eq!(Fingerprint::of(&d, FILE), one, "stable while untouched");
        std::fs::write(d.join(FILE), "three").unwrap();
        assert_ne!(Fingerprint::of(&d, FILE), one, "size moved");
        std::fs::remove_file(d.join(FILE)).unwrap();
        assert_eq!(Fingerprint::of(&d, FILE), absent);
        std::fs::write(d.join("notes-3.txt"), "other").unwrap();
        assert_eq!(Fingerprint::of(&d, FILE), absent, "another tab's file is not this one's");
        assert_ne!(Fingerprint::of(&d, "notes-3.txt"), absent);
    }

    /// M-2: the kept text is released only once the pad is built, just before it is stored, so an
    /// open that returns early or panics keeps it.
    #[test]
    fn the_kept_text_is_released_just_before_the_pad_is_stored() {
        let src = include_str!("surface.rs");
        let open = &src[src.find("fn notes_open").unwrap()..];
        let open = &open[..open.find("\n    /// The seat's data device").unwrap()];
        let release = open.find("self.notes.unsaved = None;").expect("released");
        let store = open.find("self.notes.open = Some(open);").expect("stored");
        assert!(open[release..store].lines().count() <= 2, "released right before the store");
        assert!(open.rfind("return;").unwrap() < release, "no early return after the release");
        assert!(!open.contains("unsaved.take()"), "never taken early");
    }

    #[test]
    fn a_panic_logs_the_place_never_the_payload() {
        let mut lines = Vec::new();
        let r: Option<()> =
            guarded_with("key", || panic!("byte index 3 is not a char boundary of `secret note`"), &mut |m| lines.push(m.to_string()));
        assert_eq!(r, None);
        assert_eq!(lines, ["notes error in key"]);
        assert_eq!(guarded_with("key", || 7, &mut |_| {}), Some(7));
    }
}
