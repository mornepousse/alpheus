//! The actions of a row: one list, read by Ctrl+K's list, the keys and a file's or symbol's card.

use super::row_action::RowAction;
use crate::matching::source::Source;
use crate::run::clip::{path_of, url_of};
use crate::state::launcher::Launcher;
use alpheus_launcher_kit::files::file_kind::FileKind;
use alpheus_surface::keys::key::Key;
use std::borrow::Cow;

const ALT: [&[&str]; 9] =
    [&["Alt", "1"], &["Alt", "2"], &["Alt", "3"], &["Alt", "4"], &["Alt", "5"], &["Alt", "6"], &["Alt", "7"], &["Alt", "8"], &["Alt", "9"]];

/// One line of the list: the action, its words, its keys as the card shows them.
pub struct ActionRow<'a> {
    pub action: RowAction,
    pub label: Cow<'a, str>,
    pub keys: &'static [&'static str],
}

/// The actions of `source` in the order they are listed: empty but on a file, symbol, clipboard,
/// app or window row. The ways of opening need `open`, the copies need `copy`; each
/// `[[file_actions]]` entry follows with its Alt+digit.
pub fn row_actions(l: &Launcher, source: Source) -> Vec<ActionRow<'_>> {
    match source {
        Source::File(i) => file_actions(l, l.recent.as_ref().and_then(|r| r.get(i)).is_some_and(|f| f.kind == FileKind::File)),
        Source::Symbol(_) => symbol_actions(l),
        Source::Clip(i) => clip_actions(l, i),
        Source::App(i) => app_actions(l, i),
        Source::Window(i) => window_actions(l, i),
        _ => Vec::new(),
    }
}

fn line<'a>(action: RowAction, label: &'a str, keys: &'static [&'static str]) -> ActionRow<'a> {
    ActionRow { action, label: Cow::Borrowed(label), keys }
}

/// A clipboard history row's actions: restore to clipboard, what its text allows (typed, flattened,
/// opened), and append to the active notepad tab. `Send to Notes` has no key of its own:
/// `Ctrl+Enter` on a clipboard row pins it. An address or a path counts only when it is the whole
/// entry.
fn clip_actions(l: &Launcher, i: usize) -> Vec<ActionRow<'_>> {
    let mut out = vec![line(RowAction::ClipCopy, "Copy", &["⏎"])];
    if let Some(clip) = l.clips.get(i) {
        let alone = clip.more_lines == 0;
        if l.config.type_argv.is_some() {
            out.push(line(RowAction::ClipType, "Type", &["Shift", "⏎"]));
        }
        if l.config.copy.is_some() && !alone {
            out.push(line(RowAction::ClipCopyLine, "Copy as one line", &[]));
        }
        if l.config.open.is_some() && alone && url_of(&clip.first).is_some() {
            out.push(line(RowAction::ClipOpenUrl, "Open URL", &[]));
        }
        if l.config.open.is_some() && alone && path_of(&clip.first).is_some() {
            out.push(line(RowAction::ClipOpenFolder, "Open folder", &[]));
        }
    }
    out.push(line(RowAction::ClipToNotes, "Send to Notes", &[]));
    out
}

/// An app's actions: its main Exec, its `.desktop` actions (`Ctrl+Enter` runs the first), the
/// terminal (not for an app that already runs in one) and its `Exec` line.
fn app_actions(l: &Launcher, i: usize) -> Vec<ActionRow<'_>> {
    let Some(app) = l.catalog.as_ref().and_then(|c| c.apps.get(i)) else { return Vec::new() };
    let mut out = vec![line(RowAction::AppOpen, "Open", &["⏎"])];
    for (n, a) in app.actions.iter().enumerate() {
        out.push(line(RowAction::AppDesktop(n), &a.name, if n == 0 { &["Ctrl", "⏎"] } else { &[] }));
    }
    if !app.terminal {
        out.push(line(RowAction::AppTerminal, "Open in terminal", &[]));
    }
    if l.config.copy.is_some() {
        out.push(line(RowAction::AppCopyExec, "Copy command", &[]));
    }
    out
}

/// A window's actions: focus, and its class and title to the clipboard (an empty one is not offered).
fn window_actions(l: &Launcher, i: usize) -> Vec<ActionRow<'_>> {
    let Some(w) = l.windows.get(i) else { return Vec::new() };
    let mut out = vec![line(RowAction::WindowFocus, "Focus", &["⏎"])];
    if l.config.copy.is_some() {
        if !w.class.is_empty() {
            out.push(line(RowAction::WindowCopyClass, "Copy class", &[]));
        }
        if !w.title.is_empty() {
            out.push(line(RowAction::WindowCopyTitle, "Copy title", &[]));
        }
    }
    out
}

/// A symbol's actions: the copies need `copy`, typing needs `type`.
fn symbol_actions(l: &Launcher) -> Vec<ActionRow<'_>> {
    let row = |action, label: &'static str, keys| ActionRow { action, label: Cow::Borrowed(label), keys };
    let mut out = Vec::new();
    if l.config.copy.is_some() {
        out.push(row(RowAction::SymbolCopy, "Copy", &["⏎"]));
        out.push(row(RowAction::SymbolCopyName, "Copy name", &["Ctrl", "⏎"]));
    }
    if l.config.type_argv.is_some() {
        out.push(row(RowAction::SymbolType, "Type", &["Shift", "⏎"]));
    }
    out
}

/// `preview`: the row is a file, not a folder (a folder has no preview).
fn file_actions(l: &Launcher, preview: bool) -> Vec<ActionRow<'_>> {
    let row = |action, label: &'static str, keys| ActionRow { action, label: Cow::Borrowed(label), keys };
    let mut out = Vec::new();
    if l.config.open.is_some() {
        out.push(row(RowAction::Open, "Open", &["⏎"]));
        out.push(row(RowAction::OpenFolder, "Open folder", &["Ctrl", "⏎"]));
    }
    if l.config.copy.is_some() {
        out.push(row(RowAction::CopyPath, "Copy path", &["Ctrl", "C"]));
        out.push(row(RowAction::CopyName, "Copy name", &["Ctrl", "Shift", "C"]));
    }
    if preview {
        out.push(row(RowAction::Preview, "Preview", &["Ctrl", "Space"]));
    }
    for (n, a) in l.config.files.actions.iter().enumerate().take(ALT.len()) {
        let keys = ALT.get(n).copied().unwrap_or(&[]);
        out.push(ActionRow { action: RowAction::User(u8::try_from(n).unwrap_or(u8::MAX)), label: Cow::Borrowed(&a.name), keys });
    }
    out
}

/// The action `k` runs directly on `source`, when the list holds it.
pub fn key_action(k: Key, source: Source, l: &Launcher) -> Option<RowAction> {
    let symbol = matches!(source, Source::Symbol(_));
    let clip = matches!(source, Source::Clip(_));
    let app = matches!(source, Source::App(_));
    let window = matches!(source, Source::Window(_));
    let want = match k {
        Key::Enter | Key::CtrlC if symbol => RowAction::SymbolCopy,
        Key::CtrlEnter if symbol => RowAction::SymbolCopyName,
        Key::ShiftEnter if symbol => RowAction::SymbolType,
        Key::Enter if clip => RowAction::ClipCopy,
        Key::ShiftEnter if clip => RowAction::ClipType,
        Key::Enter if app => RowAction::AppOpen,
        Key::CtrlEnter if app => RowAction::AppDesktop(0),
        Key::Enter if window => RowAction::WindowFocus,
        _ if clip || app || window => return None,
        Key::Enter => RowAction::Open,
        Key::CtrlEnter => RowAction::OpenFolder,
        Key::CtrlC => RowAction::CopyPath,
        Key::CtrlShiftC => RowAction::CopyName,
        Key::CtrlSpace if !symbol => RowAction::Preview,
        Key::Alt(n) if !symbol => RowAction::User(n.checked_sub(1)?),
        _ => return None,
    };
    row_actions(l, source).iter().any(|r| r.action == want).then_some(want)
}
