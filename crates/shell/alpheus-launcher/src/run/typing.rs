//! A picked symbol typed into the focused window once the box has closed, and recorded if it started.

use alpheus_base::log::write as log;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::executor::Executor;
use alpheus_launcher_kit::usage::history::History;
use std::path::Path;

/// Where the open's history lives, kept past the box's close: the file, its bound, the clock.
pub type HistoryAt<'a> = Option<(&'a Path, usize, u64)>;

/// Types `text` with `argv`, the symbol on its stdin and never its argv, once the box is gone
/// (the focus is back on the window that gets the keys). No scope, no wait; a failure is a fixed
/// line, and tells the caller so.
pub fn type_text(exec: &dyn Executor, argv: &Argv, text: &str) -> bool {
    let started = argv.with(|prog, args| exec.spawn_with_input(prog, args, &[text.as_bytes()])).is_ok();
    if !started {
        log("launcher: symbol not typed");
    }
    started
}

/// `type_text`, then the pick is recorded as a copy's is, but only once the command started: a
/// failed typing leaves no entry. The box (and its in-memory history) is gone by now, so the file
/// is read, one id added and written back.
pub fn type_recorded(exec: &dyn Executor, (argv, text, record): (&Argv, &str, &str), history: HistoryAt) -> bool {
    if !type_text(exec, argv, text) {
        return false;
    }
    remember(record, history);
    true
}

/// The symbol handed to the copy program, since it could not be typed. The words to tell the user.
pub fn copy_instead(exec: &dyn Executor, copy: Option<&Argv>, text: &str) -> &'static str {
    let copied = copy.is_some_and(|copy| copy.with(|prog, args| exec.spawn_with_input(prog, args, &[text.as_bytes()])).is_ok());
    if copied {
        return "symbol not typed: copied instead";
    }
    log("launcher: symbol not copied");
    "symbol not typed"
}

/// What to tell the user after a typing: nothing when the symbol went in; otherwise it is handed to
/// the copy program (`copy_instead`), and the words are its own.
pub fn copy_if_untyped(exec: &dyn Executor, typed: bool, copy: Option<&Argv>, text: &str) -> Option<&'static str> {
    (!typed).then(|| copy_instead(exec, copy, text))
}

/// `copy_instead`'s words for a clipboard entry's text rather than a symbol.
pub fn of_text(said: &'static str) -> &'static str {
    if said == "symbol not typed: copied instead" { "text not typed: copied instead" } else { "text not typed" }
}

/// Ids only, never typed text; a save error is logged, not shown.
/// On the event loop: one small read, write and rename, no fsync (`History::save`;
/// a crash may lose the last use, never the file).
pub(crate) fn remember(record: &str, history: HistoryAt) {
    if record.is_empty() {
        return;
    }
    let Some((path, limit, now)) = history else { return };
    let Some(mut h) = History::load_for_update(path, limit, now) else { return log("launcher history not updated") };
    h.record(record, now);
    if let Err(e) = h.save(path) {
        log(&format!("launcher history not saved ({})", alpheus_base::log::error_word(&e)));
    }
}
