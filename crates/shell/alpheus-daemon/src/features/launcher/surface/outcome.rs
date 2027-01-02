//! Three answers of `launcher_outcome_inner` that need no more than the app.
//!
//! They are a history row's copy, a dmenu client's reply and a symbol typed after the box closes.

use super::*;
use crate::features::notify::{Posting, plain_notice};
use alpheus_launcher::run::clip::{ClipPlace, perform_clip};
use alpheus_launcher::state::clip_act::ClipAct;
use alpheus_launcher::state::queries::Queries;
use alpheus_launcher_kit::files::mounts::Mounts;
use alpheus_launcher_kit::files::recent::read_mounts;
use smithay_client_toolkit::reexports::client::Proxy;
use smithay_client_toolkit::registry::ProvidesRegistryState;
use std::path::Path;

/// Quick Look: the file the selection now names is asked of the loader thread before the draw (the
/// pane shows an ellipsis until its mail comes; nothing when the preview is off or the box closed).
pub(super) fn preview_sync(app: &mut App) {
    use crate::features::launcher::host::scan_mail::start_loader;
    use alpheus_launcher::files::preview::{loader::sync, preview_env::PreviewEnv};
    if app.launcher.as_ref().is_none_or(|o| o.model.preview.is_none()) {
        return;
    }
    let Some(tx) = app.mail.clone() else { return };
    let Some(open) = app.launcher.as_mut() else { return };
    if let Some(env) = PreviewEnv::from_env(|k| std::env::var_os(k)) {
        sync(&mut open.model, &env, |job| start_loader(job, tx));
    }
}

/// A history row's Enter: the entry becomes the clipboard again; a failure shows in the box.
pub(super) fn clip_to_selection(app: &mut App, id: u64) {
    let qh = app.qh.clone();
    let result = app
        .clipboard_guarded("copy", |app| app.clipboard.as_mut().map(|c| c.copy(&qh, id)))
        .flatten()
        .unwrap_or_else(|| Err(crate::features::clipboard::app::NOT_AVAILABLE.into()));
    match result {
        Ok(()) => app.launcher_close(CloseReason::Activated),
        Err(m) => {
            if let Some(open) = app.launcher.as_mut() {
                open.model.show_message(m);
            }
            app.launcher_redraw();
        }
    }
}

/// A history row's `Send to Notes`: appends the entry's text to the active notepad tab without
/// ever logging it; closes the launcher on success or shows the refusal in the box.
pub(super) fn clip_to_notes(app: &mut App, id: u64) {
    let text = app.clipboard_guarded("read", |app| app.clipboard.as_ref().and_then(|c| c.text_of(id))).flatten();
    let reply = match text {
        Some(text) => {
            app.notes_guarded("append", |app| app.notes_append(&text)).unwrap_or_else(|| Reply::Error("notes append failed".into()))
        }
        None => Reply::Error(crate::features::clipboard::app::NOT_AVAILABLE.into()),
    };
    match reply {
        Reply::Done => app.launcher_close(CloseReason::Activated),
        Reply::Error(m) => {
            if let Some(open) = app.launcher.as_mut() {
                open.model.show_message(m);
            }
            app.launcher_redraw();
        }
        _ => {}
    }
}

/// A history row's other actions (`perform_clip`): the entry's whole text, read now, wiped after.
/// A refusal shows in the box, which stays open.
pub(super) fn clip_run(app: &mut App, id: u64, act: ClipAct) {
    let text = app.clipboard_guarded("read", |app| app.clipboard.as_ref().and_then(|c| c.text_of(id))).flatten();
    let done = match text {
        Some(mut text) => {
            let done = run_clip(app, act, &text);
            wipe(&mut text);
            done
        }
        None => Err(crate::features::clipboard::app::NOT_AVAILABLE.into()),
    };
    match done {
        Ok(Done::Type { argv, mut text, record }) => {
            type_after_close(app, (&argv, &text, &record));
            wipe(&mut text);
        }
        Ok(Done::ShowFolder(items)) => show_after_close(app, items),
        // Named one by one: a new `Done` a clipboard action may answer must be handled here.
        Ok(Done::Close | Done::Reply(_) | Done::Timer { .. } | Done::Builtin(_) | Done::BuiltinChoice(..)) => {
            app.launcher_close(CloseReason::Activated);
        }
        Err(m) => {
            if let Some(open) = app.launcher.as_mut() {
                open.model.show_message(m);
            }
            app.launcher_redraw();
        }
    }
}

/// `act` with the open box's programs and `$PATH`; the home and the mount table only for a folder.
fn run_clip(app: &mut App, act: ClipAct, text: &str) -> Result<Done, String> {
    let App { launcher, exec, .. } = app;
    let open = launcher.as_ref().ok_or_else(|| "the list changed: try again".to_string())?;
    let run = RunContext { exec: exec.as_ref(), spawner: open.spawner, path_dirs: &open.model.path_dirs };
    let ctx = Launch::new(run, None);
    let folder = act == ClipAct::OpenFolder;
    let mounts = folder.then(|| read_mounts(Path::new("/proc/self/mountinfo")).filter(Mounts::has_root)).flatten();
    let home = folder.then(|| std::env::var_os("HOME")).flatten();
    let place = ClipPlace { home: home.as_ref().map(Path::new), mounts: mounts.as_ref() };
    perform_clip(&open.model, &ctx, act, text, &place)
}

/// The dmenu client's answer: sent, then a typed password wiped from the daemon's copy.
pub(super) fn reply_to_client(pending: Option<Pending>, reply: &mut Reply, password: bool) {
    if let Some(p) = pending {
        p.reply(reply);
    }
    if let (Reply::Chosen(text), true) = (reply, password) {
        wipe(text);
    }
}

/// A symbol to type: the box closes, the close is sent to the compositor now (not at the loop's next
/// turn, or the keys land on a box about to go), then the typing command starts and the pick is
/// recorded if it did. One that cannot start has the symbol copied, and a bubble says so.
pub(super) fn type_after_close(app: &mut App, (argv, text, record): (&alpheus_common::exec::argv::Argv, &str, &str)) {
    let at = app.launcher.as_ref().and_then(|o| Some((o.history_path.clone()?, o.model.config.history, o.model.now)));
    let copy = app.launcher.as_ref().and_then(|o| o.model.config.copy.clone());
    app.launcher_close(CloseReason::Activated);
    // A flush that fails (`WouldBlock` on a full socket) is ignored: the close is queued all the
    // same, and the typing goes ahead.
    if let Some(backend) = app.registry().registry().backend().upgrade() {
        let _ = backend.flush();
    }
    let history = at.as_ref().map(|(p, n, t)| (p.as_path(), *n, *t));
    let typed = run::typing::type_recorded(app.exec.as_ref(), (argv, text, record), history);
    if let Some(said) = run::typing::copy_if_untyped(app.exec.as_ref(), typed, copy.as_ref(), text) {
        // A clipboard entry's text records nothing; a symbol's pick does.
        let said = if record.is_empty() { run::typing::of_text(said) } else { said };
        app.bus.post(plain_notice(said, ""), Posting::PLAIN);
    }
}

/// Open folder: the box closes, then the file manager is asked (`show::start`).
pub(super) fn show_after_close(app: &mut App, items: alpheus_launcher::files::show::ShowItems) {
    app.launcher_close(CloseReason::Activated);
    crate::features::launcher::show::start(app, items);
}

/// Ctrl+R with the history on: the file is read now, never kept by the box, and the rows go to the
/// sheet (`Queries::load`; a missing or unreadable file is an empty sheet).
pub(super) fn recall(app: &mut App) {
    if let Some(open) = app.launcher.as_mut()
        && let Some(path) = open.model.queries_path.clone()
    {
        let rows = Queries::load(&path, open.model.config.files.query_history).rows().to_vec();
        open.model.open_recall(rows);
    }
    app.launcher_redraw();
}

/// Delete in the sheet: the query leaves the file. A failure logs a fixed word, never the query.
pub(super) fn forget_query(app: &mut App, query: &str) {
    if let Some(open) = app.launcher.as_ref()
        && let Some(path) = open.model.queries_path.as_deref()
        && let Some(mut q) = Queries::load_for_update(path, open.model.config.files.query_history)
    {
        q.forget(query);
        if q.save(path).is_err() {
            log("launcher queries: unwritable");
        }
    }
    app.launcher_redraw();
}
