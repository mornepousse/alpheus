//! The command line of each kind of row: an app, typed shell text, a tool entry, a user's file action.

use crate::files::show::path_uri;
use alpheus_common::exec::argv::{Argv, ArgvError};
use alpheus_config::tools::{
    entry_config::EntryConfig,
    limits::{CHOICE_PLACEHOLDER, TEXT_PLACEHOLDER},
};
use alpheus_launcher_kit::desktop::bad_exec::BadExec;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::desktop::exec_context::{ExecContext, exec_command};
use alpheus_launcher_kit::files::recent_file::RecentFile;

/// Main Exec or action `action`; Terminal=true → terminal + argv.
pub fn app_argv(entry: &DesktopEntry, action: Option<usize>, terminal: &Argv) -> Result<Argv, String> {
    let exec = match action {
        None => &entry.exec,
        Some(i) => &entry.actions.get(i).ok_or_else(|| format!("{}: no action {i}", entry.name))?.exec,
    };
    let ctx = ExecContext { name: &entry.name, icon: entry.icon.as_deref(), path: &entry.path };
    let command = exec_command(exec, &ctx).map_err(|BadExec(m)| format!("{}: invalid Exec ({m})", entry.name))?;
    Ok(if entry.terminal { command.after(terminal) } else { command })
}

/// ["sh", "-c", "--", text], prefixed by `terminal` when Some: typed text
/// starting with `-` or `+` would otherwise be read by `sh` as an option (a
/// deliberate guard, not something `sh` does on its own).
pub fn shell_argv(text: &str, terminal: Option<&Argv>) -> Result<Argv, ArgvError> {
    let shell = Argv::fixed(&["sh", "-c", "--", "{text}"]).fill(&[("{text}", text)])?;
    Ok(match terminal {
        Some(terminal) => shell.after(terminal),
        None => shell,
    })
}

/// A user entry's argv: `run` with `terminal` or `terminal_hold` in front, and the
/// one element that is exactly `{choice}` replaced by the chosen line, and the one that is exactly
/// `{text}` by the typed text, each whole: a space, a quote, `;`, `-rf` or `{choice}` in them stays
/// inside that one argument (no shell is involved).
pub fn tool_argv(
    e: &EntryConfig,
    choice: Option<&str>,
    text: Option<&str>,
    terminal: &Argv,
    terminal_hold: &Argv,
) -> Result<Argv, ArgvError> {
    let values: Vec<(&str, &str)> =
        [(CHOICE_PLACEHOLDER, choice), (TEXT_PLACEHOLDER, text)].into_iter().filter_map(|(at, v)| Some((at, v?))).collect();
    let run = e.run.fill(&values)?;
    Ok(if e.hold {
        run.after(terminal_hold)
    } else if e.terminal {
        run.after(terminal)
    } else {
        run
    })
}

/// A user file action's argv: `run`, each element that is exactly `{path}`, `{uri}`, `{name}` or
/// `{dir}` replaced by that of the file, whole (`Argv::fill`); no shell is involved.
pub fn user_argv(run: &Argv, file: &RecentFile) -> Result<Argv, ArgvError> {
    let uri = path_uri(&file.path);
    run.fill(&[("{path}", &file.path), ("{uri}", &uri), ("{name}", file.name()), ("{dir}", file.parent())])
}
