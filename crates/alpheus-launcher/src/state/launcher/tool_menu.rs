//! Tools mode's opening and its state: the catalog, the Keybindings level, the rows, the deliveries.

use super::*;

impl Launcher {
    /// The Tools menu alone (`alpheus-launch --tools`): the root of its catalog, no modes row, no
    /// apps, no windows.
    pub fn for_tools(config: LauncherConfig, catalog: ToolsCatalog, history: History, now: u64) -> Launcher {
        let mut l = Launcher::new(config, Mode::Tools);
        l.origin = Origin::Tools;
        l.history = history;
        l.now = now;
        l.tools = Some(ToolsState::new(catalog));
        l.refilter();
        l
    }

    /// The Tools catalog of a Mod+Space open (its typed search ranks the entries, the `/` prefix
    /// jumps in): refilters, keeping the selection by identity like `set_entries`. A catalog with
    /// no entry installs nothing (the `/` stays text). It drops an opened panel: a `--tools` open
    /// must open it again (`open_panel`).
    pub fn set_tools(&mut self, catalog: ToolsCatalog) {
        if catalog.entries.is_empty() {
            return;
        }
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.tools = Some(ToolsState::new(catalog));
        self.tool_level_key = None;
        self.ranker.forget();
        self.refilter_keeping(kept);
    }

    /// The wallpaper folder the Tools catalog's Wallpaper built-in lists (`ToolsState::with_folder`),
    /// once its catalog is set; nothing without one.
    pub fn set_tools_folder(&mut self, dir: Option<PathBuf>) {
        self.tools = self.tools.take().map(|t| t.with_folder(dir));
    }

    pub fn tools(&self) -> Option<&ToolsState> {
        self.tools.as_ref()
    }

    /// The bindings the host read for `Outcome::OpenBinds`: the Keybindings level opens on them,
    /// its query empty, ← and Esc back on the row it was entered from.
    pub fn open_binds(&mut self, binds: Binds) {
        let from = self.binds_from.take().unwrap_or(0);
        let Some(t) = self.tools.as_mut() else { return };
        t.open_binds(binds, from);
        self.level_changed();
    }

    /// `alpheus-launch --binds`: the Keybindings level opened on `binds` with nothing beneath it,
    /// so Esc and ← close the box instead of landing on a panel never shown.
    pub fn open_binds_alone(&mut self, binds: Binds) {
        let Some(t) = self.tools.as_mut() else { return };
        t.open_binds_alone(binds);
        self.level_changed();
    }

    /// Whether the Tools mode shows the Keybindings level.
    pub fn at_binds(&self) -> bool {
        self.mode == Mode::Tools && self.tools.as_ref().is_some_and(|t| t.binds().is_some())
    }

    /// The rows the `Source::Tool` hits index.
    pub fn tool_rows(&self) -> &[ToolRow] {
        match &self.tools {
            Some(t) if self.tool_flat_shown => t.flat().0,
            Some(_) => &self.tool_level,
            None => &[],
        }
    }

    /// A state the reader read: the row's switch.
    pub fn adopt_state(&mut self, entry: usize, on: Option<bool>) {
        let Some(t) = self.tools.as_mut() else { return };
        t.adopt_state(entry, on);
        self.reshape();
    }

    /// A `choices_cmd` delivery: false when stale. A failed read leaves the level empty and says so.
    pub fn adopt_choices(&mut self, entry: usize, token: u64, lines: Vec<String>, failed: bool) -> bool {
        let Some(t) = self.tools.as_mut() else { return false };
        if !t.adopt_choices(entry, token, lines, failed) {
            return false;
        }
        if failed {
            self.message = Some("could not read the choices".into());
        }
        self.ranker.forget();
        self.refilter();
        true
    }

    /// The question's instant, while one is pending (the host's one timer).
    pub fn tools_deadline(&self) -> Option<Instant> {
        self.tools.as_ref().and_then(ToolsState::next_deadline)
    }

    /// True when the question expired at `now`: its row is redrawn.
    pub fn tools_expire(&mut self, now: Instant) -> bool {
        self.tools.as_mut().is_some_and(|t| t.expire(now))
    }
}
