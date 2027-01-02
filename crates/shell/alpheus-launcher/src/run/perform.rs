//! An activation carried out: the program looked up, the command started through the executor, the use recorded.

use crate::files::show::show_items;
use crate::run::argv::{app_argv, shell_argv, tool_argv, user_argv};
use crate::run::done::Done;
use crate::run::launch::Launch;
use crate::run::typing;
use crate::state::activation::Activation;
use crate::state::file_action::FileAction;
use crate::state::launcher::Launcher;
use crate::state::queries::Queries;
use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::table::BUILTINS;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::entry_kind::EntryKind;
use crate::tools::nav::tool_action::ToolAction;
use alpheus_bar::launch::run::{failure, focus_window, launch};
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::{Argv, ArgvError};
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::scope::has_program;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::scrub::wipe;
use alpheus_launcher_kit::sources::lines::run_argv;
use alpheus_launcher_kit::usage::keys::{app_key, command_key, source_key};

/// The use recorded in the open box's history, then in the file.
fn remember(l: &mut Launcher, ctx: &Launch, key: &str) {
    let Some(path) = ctx.history_path() else { return };
    l.history.record(key, l.now);
    typing::remember(key, Some((path, l.config.history, l.now)));
}

/// The calculator's answer or a picked symbol on the copy program's stdin (never its argv, never
/// a scope): a missing program is said, and the box stays open. A symbol is recorded by its id
/// alone once copied; the answer never is.
fn copy(l: &mut Launcher, ctx: &Launch, text: &str, record: Option<String>) -> Result<(), String> {
    hand_to_copy(l, ctx, text)?;
    if let Some(key) = record {
        remember(l, ctx, &key);
    }
    Ok(())
}

/// `text` on the copy program's stdin, nothing recorded.
pub(super) fn hand_to_copy(l: &Launcher, ctx: &Launch, text: &str) -> Result<(), String> {
    let command = l.config.copy.as_ref().ok_or_else(|| "copy: no program configured".to_string())?;
    let prog = command.program();
    if !has_program(ctx.run().path_dirs, prog) {
        return Err(failure(prog, ExecError::NotFound));
    }
    command.with(|prog, args| ctx.run().exec.spawn_with_input(prog, args, &[text.as_bytes()])).map_err(|e| failure(prog, e))
}

/// Starts a line built for this activation: one that is no command fails as a launch does, naming
/// `program`, and starts nothing.
fn start(ctx: &Launch, program: &str, line: Result<Argv, ArgvError>) -> Result<(), String> {
    launch(ctx.run(), &line.map_err(|e| failure(program, e.into()))?)
}

/// Starts `open` with `target` (a path, a URL) as its last argument.
pub(super) fn start_open(l: &Launcher, ctx: &Launch, target: &str) -> Result<(), String> {
    let open = l.config.open.as_ref().ok_or_else(|| "open: no program configured".to_string())?;
    start(ctx, open.program(), open.with_arg(target))
}

/// Open folder for the file `path` held by `parent`: the file manager is asked to show it
/// (`Done::ShowFolder`); without `gdbus` the parent is opened at once.
pub(super) fn show_in_folder(l: &Launcher, ctx: &Launch, path: &str, parent: &str) -> Result<Done, String> {
    if has_program(ctx.run().path_dirs, "gdbus") {
        return Ok(Done::ShowFolder(show_items(path, parent, &l.config, ctx.run().spawner)));
    }
    if l.config.open.is_none() {
        return Err(failure("gdbus", ExecError::NotFound));
    }
    start_open(l, ctx, parent).map(|()| Done::Close)
}

/// A file row's action. Never recorded: a path is not an id the history may hold. Open folder asks
/// the file manager (`Done::ShowFolder`); without `gdbus` it opens the parent at once.
fn perform_file(l: &mut Launcher, index: usize, action: FileAction, ctx: &Launch) -> Result<Done, String> {
    let gone = || "the list changed: try again".to_string();
    let file = l.recent.as_ref().and_then(|r| r.get(index)).ok_or_else(gone)?.clone();
    match action {
        FileAction::Open => start_open(l, ctx, &file.path)?,
        FileAction::OpenFolder => return show_in_folder(l, ctx, &file.path, file.parent()),
        FileAction::CopyPath => copy(l, ctx, &file.path, None)?,
        FileAction::CopyName => copy(l, ctx, file.name(), None)?,
        FileAction::User(n) => {
            let run = &l.config.files.actions.get(n).ok_or_else(gone)?.run;
            start(ctx, run.program(), user_argv(run, &file))?;
        }
    }
    Ok(Done::Close)
}

/// A picked symbol to type: the program is looked up while the box is open (a missing one is said
/// and the box stays), the pick is recorded, and nothing is spawned here; the glue closes the
/// box first, then calls `type_text`.
fn type_pick(l: &Launcher, ctx: &Launch, text: String, record: &str) -> Result<Done, String> {
    let command = l.config.type_argv.as_ref().ok_or_else(|| "type: no program configured".to_string())?;
    if !has_program(ctx.run().path_dirs, command.program()) {
        return Err(failure(command.program(), ExecError::NotFound));
    }
    Ok(Done::Type { argv: command.clone(), text, record: record.to_string() })
}

/// A Tools menu row. A built-in is recorded under `tool:builtin:<id>` and handed
/// back for the glue to replay; a user entry is launched through the scope, recorded under its
/// key (a fixed choice under its own; a `choices_cmd` line never), and logged by position only.
// one row per kind of choices: each case reads on its own.
#[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
fn perform_tool(l: &mut Launcher, action: ToolAction, ctx: &Launch) -> Result<Done, String> {
    let gone = || "the list changed: try again".to_string();
    match action {
        // A built-in's fixed choice is kept as `tool:builtin:<id>/<choice>` (the catalog's own key);
        // what was typed never is.
        ToolAction::Builtin { index, choice, text: _ } => {
            let b = BUILTINS.get(index).ok_or_else(gone)?;
            let id = b.id;
            match choice {
                // The shutdown's choice (a time) is not worth ranking by, and a wallpaper's (a file
                // name) is never kept: recorded under the built-in alone, and replayed by the glue.
                Some(c) if matches!(b.action, BuiltinAction::Shutdown | BuiltinAction::Wallpaper) => {
                    remember(l, ctx, &format!("tool:builtin:{id}"));
                    Ok(Done::BuiltinChoice(index, c))
                }
                Some(c) => {
                    remember(l, ctx, &format!("tool:builtin:{id}/{c}"));
                    Ok(Done::Builtin(index))
                }
                None => {
                    remember(l, ctx, &format!("tool:builtin:{id}"));
                    Ok(Done::Builtin(index))
                }
            }
        }
        ToolAction::User { entry, choice, text } => {
            let catalog = &l.tools().ok_or_else(gone)?.catalog;
            let e = catalog.entries.get(entry).ok_or_else(gone)?;
            let EntryKind::User(at) = e.kind else { return Err(gone()) };
            let config = l.config.tools.entries.get(at).ok_or_else(gone)?;
            let argv = tool_argv(config, choice.as_deref(), text.as_deref(), &l.config.terminal, &l.config.terminal_hold);
            let key = match (&e.choices, &choice) {
                (Choices::Fixed(_), Some(c)) => Some(catalog.choice_key(entry, c)),
                // A process list or a file name is never kept.
                (Choices::Command, _) => None,
                (_, None) => Some(e.key.clone()),
                (Choices::None, Some(_)) => None,
            };
            let i = config.position;
            start(ctx, config.run.program(), argv)?;
            log(&format!("tools: entry {i} run"));
            if let Some(key) = key {
                remember(l, ctx, &key);
            }
            Ok(Done::Close)
        }
    }
}

/// Looks the program up in `path_dirs` (`argv[0]` after the terminal is prepended; windows
/// excepted), spawns through the executor (systemd-run NotFound → retried Detached), records
/// history (apps under app_key, actions under their app, commands under command_key; Shell and
/// windows never recorded; a source entry runs its source's `run` with the whole line as one
/// argument, recorded under source_key) then saves it (a save error is logged, not shown; no fsync on the event
/// loop). Err(message) on a missing program or a spawn failure: the caller shows it in the box
/// and stays open.
pub fn perform(l: &mut Launcher, a: Activation, ctx: &Launch) -> Result<Done, String> {
    let keep = l.keeps_query(&a);
    let done = act(l, a, ctx)?;
    if keep {
        record_query(l);
    }
    Ok(done)
}

/// The search that led to the action just done goes on top of the query history (read and written
/// back: nothing of it stays in memory). Only the fixed word is logged on a failure.
fn record_query(l: &Launcher) {
    let Some(path) = l.queries_path.as_deref() else { return };
    // A history that exists but cannot be read is left alone, never replaced by one row.
    let Some(mut q) = Queries::load_for_update(path, l.config.files.query_history) else { return };
    q.record(&l.query);
    if q.save(path).is_err() {
        log("launcher queries: unwritable");
    }
}

fn act(l: &mut Launcher, a: Activation, ctx: &Launch) -> Result<Done, String> {
    let gone = || "the list changed: try again".to_string();
    match a {
        // Never recorded: no typed text, and a dmenu line is not an app.
        Activation::Choose { mut text, line } if l.index => {
            wipe(&mut text);
            return Ok(Done::Reply(Reply::Index(line)));
        }
        Activation::Choose { text, .. } => return Ok(Done::Reply(Reply::Chosen(text))),
        Activation::App { index, action } => {
            let entry = l.catalog.as_ref().and_then(|c| c.apps.get(index)).ok_or_else(gone)?;
            let argv = app_argv(entry, action, &l.config.terminal)?;
            let key = app_key(&entry.id);
            launch(ctx.run(), &argv)?;
            remember(l, ctx, &key);
        }
        // Ctrl+K's `Open in terminal`: the main Exec, held open like a command.
        Activation::AppTerminal { index } => {
            let entry = l.catalog.as_ref().and_then(|c| c.apps.get(index)).ok_or_else(gone)?;
            let argv = app_argv(entry, None, &l.config.terminal)?.after(&l.config.terminal_hold);
            let key = app_key(&entry.id);
            launch(ctx.run(), &argv)?;
            remember(l, ctx, &key);
        }
        Activation::Command { index, terminal } => {
            let name = l.catalog.as_ref().and_then(|c| c.commands.get(index)).ok_or_else(gone)?.clone();
            // By itself, never through `sh -c`: the held terminal runs the name as its argv.
            // A file's name on `$PATH`, known at run time: checked here.
            let alone = Argv::new(vec![name.clone()]);
            let line = alone.map(|c| if terminal { c.after(&l.config.terminal_hold) } else { c });
            start(ctx, &name, line)?;
            remember(l, ctx, &command_key(&name));
        }
        Activation::Entry(i) => {
            let entries = l.entries.as_ref().ok_or_else(gone)?;
            let item = entries.items.get(i).ok_or_else(gone)?;
            let source = entries.sources.get(item.source).ok_or_else(gone)?;
            let argv = run_argv(&source.run, &item.line);
            let key = source_key(&source.name, &item.line);
            start(ctx, source.run.program(), argv)?;
            remember(l, ctx, &key);
        }
        Activation::Shell { text, terminal } => {
            let terminal = terminal.then_some(&l.config.terminal_hold);
            start(ctx, terminal.map_or("sh", Argv::program), shell_argv(&text, terminal))?;
        }
        Activation::Copy { text, record } => copy(l, ctx, &text, record)?,
        Activation::Type { text, record } => return type_pick(l, ctx, text, &record),
        // Never recorded: the label is the user's own words.
        Activation::Timer { secs, label } => return Ok(Done::Timer { secs, label }),
        // The `?` row: `open` with the URL as its last argument, in a scope like an app; never
        // recorded, and a failure names the program only (the URL holds what the user typed).
        Activation::Open { url } => start_open(l, ctx, &url)?,
        Activation::File { index, action } => return perform_file(l, index, action, ctx),
        // A history row never runs here: the app copies or appends it from its own history first.
        Activation::Clip { .. } | Activation::ClipToNotes { .. } | Activation::ClipRun { .. } => {
            return Err("not a launcher action".to_string());
        }
        Activation::Tool(action) => return perform_tool(l, action, ctx),
        Activation::Window(i) => {
            let selector = &l.windows.get(i).ok_or_else(gone)?.selector;
            let focus = &l.config.focus;
            focus_window(ctx.run().exec, focus, selector).map_err(|e| failure(focus.program(), e))?;
        }
    }
    Ok(Done::Close)
}
