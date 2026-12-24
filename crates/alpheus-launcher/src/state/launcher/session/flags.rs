//! The small questions a `Launcher` answers about its kind of box, and the notes it shows.

use crate::state::launcher::*;

impl Launcher {
    /// The instant of the next key or click (the Clear question's clock).
    pub fn set_now(&mut self, at: Instant) {
        self.at = Some(at);
    }

    /// Whether the Clear row asks `Clear? ⏎` (the view draws it).
    pub fn clear_question(&self) -> bool {
        self.clear_asked.is_some()
    }

    pub fn is_switcher(&self) -> bool {
        self.switcher && self.mode == Mode::Windows
    }

    pub fn is_script(&self) -> bool {
        self.mode == Mode::Script
    }

    /// Whether the box draws the modes row: not a script menu, the calculator or the switcher.
    /// The Tools menu of a `--tools` open has none; one entered from Mod+Space keeps the row it
    /// was laid out with (the layout is decided once per open).
    pub fn has_modes(&self) -> bool {
        !self.is_bare() && !self.is_switcher() && self.origin != Origin::Tools
    }

    /// A menu with no modes row and no preview: a script's, the calculator's or the history's.
    pub fn is_bare(&self) -> bool {
        matches!(self.mode, Mode::Script | Mode::Calc | Mode::Clipboard | Mode::Processes)
    }

    pub fn show_message(&mut self, m: String) {
        self.message = Some(m);
    }

    /// launcher.toml's error (`LauncherConfig::ignored`) on the help line, at the open, unless
    /// another message is there.
    pub fn say_ignored(&mut self) {
        if self.message.is_none() {
            self.message = self.config.ignored.clone();
        }
    }
}
