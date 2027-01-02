//! What the launcher's panel says in words: the footer's keys, the empty list, the empty field.

use super::ITEM_SEPARATOR;
use crate::files::action_row::row_actions;
use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::prefix::{self, Prefix};
use crate::state::launcher::Launcher;
use crate::view::hints::Hint;

const OPEN_HINTS: [Hint; 3] = [(&["⏎"], "Open"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const FOCUS_HINTS: [Hint; 3] = [(&["⏎"], "Focus"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const FOCUS_LIST_HINTS: [Hint; 4] = [(&["⏎"], "Focus"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const START_HINTS: [Hint; 3] = [(&["⏎"], "Start"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const RUN_HINTS: [Hint; 3] = [(&["⏎"], "Run"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const DETACH_HINTS: [Hint; 4] = [(&["⏎"], "Run"), (&["Ctrl", "⏎"], "Detached"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const SHELL_HINTS: [Hint; 4] = [(&["⏎"], "Run"), (&["Ctrl", "⏎"], "In terminal"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const CALC_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Ctrl", "⏎"], "Copy all"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const CALC_BARE_HINTS: [Hint; 3] = [(&["⏎"], "Copy"), (&["Ctrl", "⏎"], "Copy all"), (&["Esc"], "Close")];
const OPEN_ACTIONS_HINTS: [Hint; 4] = [(&["⏎"], "Open"), (&["→"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const WEB_HINTS: [Hint; 3] = [(&["⏎"], "Search"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const COPY_HINTS: [Hint; 3] = [(&["⏎"], "Copy"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const SNIPPET_TYPE_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Shift", "⏎"], "Type"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const TYPE_HINTS: [Hint; 3] = [(&["Shift", "⏎"], "Type"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const MODE_CLOSE_HINTS: [Hint; 2] = [(&["Tab"], "Mode"), (&["Esc"], "Close")];
const CHOOSE_HINTS: [Hint; 2] = [(&["⏎"], "Choose"), (&["Esc"], "Cancel")];
const SWITCH_HINTS: [Hint; 3] = [(&["⏎"], "Focus"), (&["Tab"], "Next"), (&["Esc"], "Close")];
const PREVIEW_HINTS: [Hint; 4] = [(&["⏎"], "Open"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Back")];
const OPEN_LIST_HINTS: [Hint; 4] = [(&["⏎"], "Open"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const COPY_LIST_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Ctrl", "K"], "Actions"), (&["Tab"], "Mode"), (&["Esc"], "Close")];
const COPY_BARE_LIST_HINTS: [Hint; 3] = [(&["⏎"], "Copy"), (&["Ctrl", "K"], "Actions"), (&["Esc"], "Close")];
const COPY_BARE_HINTS: [Hint; 2] = [(&["⏎"], "Copy"), (&["Esc"], "Close")];
const CLIP_HINTS: [Hint; 4] = [(&["⏎"], "Copy"), (&["Ctrl", "⏎"], "Pin"), (&["Del"], "Forget"), (&["Esc"], "Close")];
const PROC_HINTS: [Hint; 3] = [(&["⏎"], "Quit"), (&["Ctrl", "⏎"], "Force kill"), (&["Esc"], "Close")];
const PROC_ASK_HINTS: [Hint; 2] = [(&["⏎"], "Force kill"), (&["Any key"], "Cancel")];
const CLOSE_HINTS: [Hint; 1] = [(&["Esc"], "Close")];
/// The history mode's empty input line (a bare `"` in All lists everything instead).
pub(super) const CLIPBOARD_PLACEHOLDER: &str = "type to filter the clipboard history";
/// The kill list's empty input line.
pub(super) const PROCESSES_PLACEHOLDER: &str = "type to filter the processes";

/// The All mode's empty field: each prefix that works, as configured, then the calculator, so the
/// prefixes are found without reading the docs (docs/features/launcher.md, "What the box says").
pub(super) fn prefix_placeholder(l: &Launcher) -> String {
    let p = &l.config.prefixes;
    let items = [
        l.config.search_enabled().then(|| "? web".to_string()),
        Some(": symbols".to_string()),
        (!p.tools.is_empty()).then(|| format!("{} tools", p.tools.trim_end())),
        (!p.files.is_empty() && l.config.files.recent_files > 0).then(|| format!("{} files", p.files.trim_end())),
        Some("$ shell".to_string()),
        l.clipboard_claimed().then(|| "\" clipboard".to_string()),
        Some(format!("{} commands", p.commands.trim_end())),
        l.snippets_claimed().then(|| "; snippets".to_string()),
        Some("2+2 maths".to_string()),
    ];
    items.into_iter().flatten().collect::<Vec<_>>().join(ITEM_SEPARATOR)
}

/// The footer's keys: what Enter does with the selected row, then the keys around it.
pub(super) fn hints(l: &Launcher) -> &'static [Hint] {
    let tabs = l.has_modes();
    let copies = l.config.copy.is_some();
    let source = l.selected_hit().map(|h| h.source);
    // Ctrl+K lists what a row can do: a file or a symbol when it can do anything, an app or a
    // window when that is more than Enter.
    let actions = source.map_or(0, |s| row_actions(l, s).len());
    let (listed, more) = (actions > 0, actions > 1);
    match (l.mode, source) {
        (_, Some(Source::File(_))) if listed && tabs && l.preview.as_ref().is_some_and(|p| p.on) => &PREVIEW_HINTS,
        (_, Some(Source::File(_))) if listed && tabs => &OPEN_LIST_HINTS,
        (_, Some(Source::Symbol(_))) if listed && copies => {
            if tabs {
                &COPY_LIST_HINTS
            } else {
                &COPY_BARE_LIST_HINTS
            }
        }
        (Mode::Processes, _) if l.proc_question() => &PROC_ASK_HINTS,
        (Mode::Processes, Some(_)) => &PROC_HINTS,
        (_, Some(Source::Clip(_))) => &CLIP_HINTS,
        (Mode::Script, Some(_)) => &CHOOSE_HINTS,
        // Enter picks the text typed when no line matches.
        (Mode::Script, None) if !l.query.is_empty() => &CHOOSE_HINTS,
        (_, Some(Source::Window(_))) if l.is_switcher() => &SWITCH_HINTS,
        (_, Some(Source::Window(_))) if more => &FOCUS_LIST_HINTS,
        (_, Some(Source::Window(_))) => &FOCUS_HINTS,
        (Mode::Commands, Some(Source::Command(_) | Source::Shell)) => &DETACH_HINTS,
        (_, Some(Source::Shell)) => &SHELL_HINTS,
        (_, Some(Source::Command(_))) => &RUN_HINTS,
        (_, Some(Source::Calc)) if copies => {
            if tabs {
                &CALC_HINTS
            } else {
                &CALC_BARE_HINTS
            }
        }
        (_, Some(Source::Symbol(_))) if copies => {
            if tabs {
                &COPY_HINTS
            } else {
                &COPY_BARE_HINTS
            }
        }
        (_, Some(Source::Snippet(_))) if copies && l.config.type_argv.is_some() => &SNIPPET_TYPE_HINTS,
        (_, Some(Source::Snippet(_))) if copies => &COPY_HINTS,
        (_, Some(Source::Snippet(_))) if l.config.type_argv.is_some() => &TYPE_HINTS,
        (_, Some(Source::Timer)) => &START_HINTS,
        (_, Some(Source::Search)) => &WEB_HINTS,
        (_, Some(Source::App(i))) if tabs && has_actions(l, i) => &OPEN_ACTIONS_HINTS,
        (_, Some(Source::App(_))) if tabs && more => &OPEN_LIST_HINTS,
        (_, Some(_)) if tabs => &OPEN_HINTS,
        _ if tabs => &MODE_CLOSE_HINTS,
        _ => &CLOSE_HINTS,
    }
}

fn has_actions(l: &Launcher, app: usize) -> bool {
    l.catalog.as_ref().and_then(|c| c.apps.get(app)).is_some_and(|e| !e.actions.is_empty())
}

/// What the empty list says: one line per mode, as the list view did; nothing under `--password`
/// (there is no list to be empty).
pub(super) fn empty(l: &Launcher) -> &'static str {
    if l.password {
        return "";
    }
    match l.mode {
        _ if let Some((p, text)) = l.prefixed() => {
            if text.is_empty() {
                prefix::hint(p)
            } else {
                "no match"
            }
        }
        Mode::All
            if l.query.trim() == "\""
                && let Some(off) = prefix::off_hint(l.clipboard) =>
        {
            off
        }
        Mode::Calc => "type an expression",
        Mode::Clipboard if l.query.trim().is_empty() => prefix::hint(Prefix::Clipboard),
        Mode::Processes if l.procs.is_empty() => "no process",
        Mode::Files if l.recent.as_ref().is_some_and(Vec::is_empty) && l.query.trim().is_empty() => "no recent files · GTK apps list them",
        Mode::Files if l.recent.is_none() => "scanning…",
        _ if l.is_switcher() => "no window open",
        _ if l.catalog.is_none() && !l.is_script() => "scanning…",
        _ => "no match",
    }
}
