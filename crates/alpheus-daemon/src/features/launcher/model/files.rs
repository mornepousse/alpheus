//! The recent files' part of the model: whether the Files tab and `~` jump exist for this open.

use super::*;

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

    /// The modes row of this open (`Mode::cycle`).
    pub fn cycle(&self) -> &'static [Mode] {
        Mode::cycle(self.files_on())
    }
}

#[cfg(test)]
mod tests;
