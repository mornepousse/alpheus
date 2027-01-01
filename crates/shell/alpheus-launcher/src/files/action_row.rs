//! The actions of a file row: one list, read by the card and by the keys.

use super::row_action::RowAction;
use crate::matching::source::Source;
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

/// The actions of `source` in the order the card lists them: empty but on a file, symbol or
/// clipboard row. Both ways of opening need `open`, the copies need `copy`; each `[[file_actions]]`
/// entry follows with its Alt+digit.
pub fn row_actions(l: &Launcher, source: Source) -> Vec<ActionRow<'_>> {
    match source {
        Source::File(i) => file_actions(l, l.recent.as_ref().and_then(|r| r.get(i)).is_some_and(|f| f.kind == FileKind::File)),
        Source::Symbol(_) => symbol_actions(l),
        Source::Clip(_) => clip_actions(),
        _ => Vec::new(),
    }
}

/// A clipboard history row's actions: restore to clipboard, or append to the active notepad tab.
/// `Send to Notes` has no key of its own: `Ctrl+Enter` on a clipboard row pins it.
fn clip_actions() -> Vec<ActionRow<'static>> {
    vec![
        ActionRow { action: RowAction::ClipCopy, label: Cow::Borrowed("Copy"), keys: &["⏎"] },
        ActionRow { action: RowAction::ClipToNotes, label: Cow::Borrowed("Send to Notes"), keys: &[] },
    ]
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
    let want = match k {
        Key::Enter | Key::CtrlC if symbol => RowAction::SymbolCopy,
        Key::CtrlEnter if symbol => RowAction::SymbolCopyName,
        Key::ShiftEnter if symbol => RowAction::SymbolType,
        Key::Enter if clip => RowAction::ClipCopy,
        _ if clip => return None,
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
