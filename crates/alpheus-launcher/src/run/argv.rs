//! The command line of each kind of row: an app, typed shell text, a tool entry, a user's file action.

use crate::files::show::path_uri;
use alpheus_base::sys::argv::fill;
use alpheus_config::tools::{
    entry_config::EntryConfig,
    limits::{CHOICE_PLACEHOLDER, TEXT_PLACEHOLDER},
};
use alpheus_launcher_kit::desktop::bad_exec::BadExec;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::desktop::exec_context::{ExecContext, exec_argv};
use alpheus_launcher_kit::files::recent_file::RecentFile;

/// Main Exec or action `action`; Terminal=true → terminal + argv.
pub fn app_argv(entry: &DesktopEntry, action: Option<usize>, terminal: &[String]) -> Result<Vec<String>, String> {
    let exec = match action {
        None => &entry.exec,
        Some(i) => &entry.actions.get(i).ok_or_else(|| format!("{}: no action {i}", entry.name))?.exec,
    };
    let ctx = ExecContext { name: &entry.name, icon: entry.icon.as_deref(), path: &entry.path };
    let argv = exec_argv(exec, &ctx).map_err(|BadExec(m)| format!("{}: invalid Exec ({m})", entry.name))?;
    if argv.is_empty() {
        return Err(format!("{}: empty Exec", entry.name));
    }
    Ok(if entry.terminal { terminal.iter().cloned().chain(argv).collect() } else { argv })
}

/// ["sh", "-c", "--", text], prefixed by `terminal` when Some: typed text
/// starting with `-` or `+` would otherwise be read by `sh` as an option (a
/// deliberate guard, not something `sh` does on its own).
pub fn shell_argv(text: &str, terminal: Option<&[String]>) -> Vec<String> {
    let shell = ["sh", "-c", "--", text].map(String::from);
    terminal.unwrap_or(&[]).iter().cloned().chain(shell).collect()
}

/// A user entry's argv: `run` with `terminal` or `terminal_hold` in front, and the
/// one element that is exactly `{choice}` replaced by the chosen line, and the one that is exactly
/// `{text}` by the typed text, each whole: a space, a quote, `;`, `-rf` or `{choice}` in them stays
/// inside that one argument (no shell is involved).
pub fn tool_argv(e: &EntryConfig, choice: Option<&str>, text: Option<&str>, terminal: &[String], terminal_hold: &[String]) -> Vec<String> {
    let front: &[String] = if e.hold {
        terminal_hold
    } else if e.terminal {
        terminal
    } else {
        &[]
    };
    let run = e.run.iter().map(|a| match (choice, text) {
        (Some(c), _) if a == CHOICE_PLACEHOLDER => c.to_string(),
        (_, Some(t)) if a == TEXT_PLACEHOLDER => t.to_string(),
        _ => a.clone(),
    });
    front.iter().cloned().chain(run).collect()
}

/// A user file action's argv: `run`, each element that is exactly `{path}`, `{uri}`, `{name}` or
/// `{dir}` replaced by that of the file, whole (`alpheus_base::sys::argv::fill`); no shell is involved.
pub fn user_argv(run: &[String], file: &RecentFile) -> Vec<String> {
    let uri = path_uri(&file.path);
    fill(run, &[("{path}", &file.path), ("{uri}", &uri), ("{name}", file.name()), ("{dir}", file.parent())])
}
