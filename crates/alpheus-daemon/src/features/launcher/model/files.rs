//! The recent files' part of the model: whether the Files tab and `~` jump exist for this open.

use super::*;
use crate::features::launcher::actions::{RowAction, key_action};

impl Launcher {
    /// The recent files are offered: the app launcher only (never a script, the calculator, the
    /// history, the Tools menu or the switcher), with `recent_files` above 0.
    pub fn files_on(&self) -> bool {
        self.origin == Origin::Apps && self.config.files.on()
    }

    /// The recent files, the open's own delivery: refilters, keeping the selection by identity like
    /// `set_catalog` (back on top unless the user moved).
    pub fn set_recent(&mut self, files: Vec<RecentFile>) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.recent = Some(files);
        self.refilter_keeping(kept);
    }

    /// A key the selected file row takes as an action (`actions::key_action`): its activation, the
    /// message when the file is gone, `None` when it is not a file's key.
    pub(super) fn apply_files(&mut self, k: Key) -> Option<Outcome> {
        let Source::File(index) = self.selected_hit()?.source else { return None };
        let Some(action) = key_action(k, Source::File(index), self) else {
            return matches!(k, Key::Alt(_) | Key::CtrlC | Key::CtrlShiftC).then_some(Outcome::Nothing);
        };
        Some(self.run_action(index, action))
    }

    /// `action` on the file `index` of the recent list. Opening a file that is gone says so.
    pub fn run_action(&mut self, index: usize, action: RowAction) -> Outcome {
        let gone = self.recent.as_ref().and_then(|r| r.get(index)).is_none_or(|f| f.missing);
        let action = match action {
            RowAction::Open => FileAction::Open,
            RowAction::OpenFolder => FileAction::OpenFolder,
            RowAction::CopyPath => FileAction::CopyPath,
            RowAction::CopyName => FileAction::CopyName,
            RowAction::User(n) => FileAction::User(usize::from(n)),
        };
        if gone && matches!(action, FileAction::Open | FileAction::OpenFolder) {
            self.show_message("the file is gone".into());
            return Outcome::Redraw;
        }
        Outcome::Activate(Activation::File { index, action })
    }

    /// The modes row of this open (`Mode::cycle`).
    pub fn cycle(&self) -> &'static [Mode] {
        Mode::cycle(self.files_on())
    }
}

#[cfg(test)]
mod tests;
