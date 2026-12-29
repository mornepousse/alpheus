//! `ToolsState`'s Keybindings level: the bindings held while it is open, its tabs, opening and dropping.

use crate::tools::binds::Binds;
use crate::tools::nav::ToolsState;
use crate::tools::nav::level::Level;

impl ToolsState {
    /// The key bindings the open Keybindings level lists: none at any other level.
    pub fn binds(&self) -> Option<&Binds> {
        self.binds.as_ref().filter(|_| self.level == Level::Binds)
    }

    /// Whether bindings are held at all, at any level: what leaving the level must have freed.
    #[cfg(test)]
    pub fn holds_binds(&self) -> bool {
        self.binds.is_some()
    }

    /// The Keybindings level's open tab: 0 is All, k is group k-1.
    pub fn bind_tab(&self) -> usize {
        self.bind_tab
    }

    /// Opens the Keybindings tab `step` places from the open one, wrapping: false off that level
    /// or with one group at most (All is then that group).
    pub fn next_bind_tab(&mut self, step: i32) -> bool {
        let Some(groups) = self.binds().map(|b| b.groups.len()).filter(|&n| n > 1) else { return false };
        let n = i64::try_from(groups + 1).unwrap_or(1);
        let to = (i64::try_from(self.bind_tab).unwrap_or(0) + i64::from(step)).rem_euclid(n);
        self.bind_tab = usize::try_from(to).unwrap_or(0);
        self.rev += 1;
        true
    }

    /// Opens the Keybindings tab `tab` (0 is All, k is group k-1; a click on it): false off that
    /// level or with no such tab.
    pub fn open_bind_tab(&mut self, tab: usize) -> bool {
        if self.binds().is_none_or(|b| tab > b.groups.len()) {
            return false;
        }
        self.bind_tab = tab;
        self.rev += 1;
        true
    }

    /// Opens the Keybindings level on `binds`, on its All tab (`selected`: the row to restore on
    /// the level left, by `up`).
    pub fn open_binds(&mut self, binds: Binds, selected: usize) {
        self.open(Level::Binds, selected);
        self.binds = Some(binds);
        self.bind_tab = 0;
    }

    /// Opens the Keybindings level on `binds` with nothing beneath it (`--binds`): `up` gives None.
    pub fn open_binds_alone(&mut self, binds: Binds) {
        self.stack.clear();
        self.level = Level::Binds;
        self.question = None;
        self.binds = Some(binds);
        self.bind_tab = 0;
        self.rev += 1;
    }

    /// Drops the bindings held: what leaving the Keybindings level, by any way, does.
    pub(in crate::tools::nav) fn drop_binds(&mut self) {
        self.binds = None;
        self.bind_tab = 0;
    }
}
