//! `Mode`, what the launcher lists: everything, one kind, or one of the lists opened alone.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    All,
    Apps,
    Windows,
    Commands,
    Script,
    /// The calculator alone (`alpheus-launch --calc`): no list, no modes row, not in `CYCLE`.
    Calc,
    /// The clipboard history alone (`alpheus-launch --clipboard`): no modes row, not in `CYCLE`.
    Clipboard,
    /// The Tools menu (`alpheus-launch --tools`, or the `/` prefix): not in `CYCLE`.
    Tools,
    /// The kill list (`alpheus-launch --kill`): the user's processes, no modes row, not in `CYCLE`.
    Processes,
    /// The recent files and folders (`~`, or Tab): the last tab, there only with `recent_files` above 0.
    Files,
}

impl Mode {
    /// The modes row, left to right (Script has no row); Files is the last and shown only when on.
    pub const CYCLE: [Mode; 5] = [Mode::All, Mode::Apps, Mode::Windows, Mode::Commands, Mode::Files];

    /// The modes row of an open: Files only when `files` (`Launcher::files_on`).
    pub fn cycle(files: bool) -> &'static [Mode] {
        Mode::CYCLE.get(..if files { 5 } else { 4 }).unwrap_or(&[])
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::All => "All",
            Mode::Apps => "Apps",
            Mode::Windows => "Windows",
            Mode::Commands => "Commands",
            Mode::Script => "Script",
            Mode::Calc => "Calculator",
            Mode::Clipboard => "Clipboard",
            Mode::Tools => "Tools",
            Mode::Processes => "Processes",
            Mode::Files => "Files",
        }
    }

    /// Next mode along `cycle` (`Mode::cycle`), wrapping; a mode outside it stays as it is.
    pub fn next(self, cycle: &[Mode]) -> Mode {
        self.step(cycle, 1)
    }

    pub fn previous(self, cycle: &[Mode]) -> Mode {
        self.step(cycle, cycle.len().saturating_sub(1))
    }

    fn step(self, cycle: &[Mode], by: usize) -> Mode {
        match cycle.iter().position(|m| *m == self) {
            Some(i) => cycle.get((i + by) % cycle.len()).copied().unwrap_or(self),
            None => self,
        }
    }
}
