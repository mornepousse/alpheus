//! The command palette (Ctrl+P): what matches the typed query, and running the chosen entry.

use crate::app::center::App;
use crate::fuzzy;
use crate::state::intent::command::{Command, palette_entries};
use crate::state::overlay::Overlay;
use std::time::Instant;

impl App {
    /// The palette entries that match what is typed, best first (all of them when nothing is typed).
    pub fn palette_matches(&self) -> Vec<(String, Command)> {
        let query = match &self.overlay {
            Overlay::Palette(p) => p.query.as_str(),
            _ => "",
        };
        let profiles = match self.data.profiles.ready() {
            Some(p) => p.available.clone(),
            None => Vec::new(),
        };
        let display_profiles: Vec<String> = self.displays.profiles.iter().map(|p| p.name.clone()).collect();
        let entries = palette_entries(&profiles, &display_profiles, &self.session);
        let labels: Vec<&str> = entries.iter().map(|(l, _)| l.as_str()).collect();
        fuzzy::rank(query, &labels).into_iter().map(|i| entries[i].clone()).collect()
    }

    /// Runs the palette's `index` entry (or the selection), then closes it.
    pub(crate) fn palette_run(&mut self, index: Option<usize>, now: Instant) {
        let sel = match &self.overlay {
            Overlay::Palette(p) => index.unwrap_or(p.selected),
            _ => return,
        };
        let matches = self.palette_matches();
        self.overlay = Overlay::None;
        if let Some((_, c)) = matches.into_iter().nth(sel) {
            self.run_command(c, now);
        }
    }
}
