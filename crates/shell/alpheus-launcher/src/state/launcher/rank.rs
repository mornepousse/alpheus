//! Ranking: the results of the query in each mode, the refilter that keeps the selection.

use super::*;
use crate::files::rank::mix_into_all;

impl Launcher {
    pub(super) fn rank(&mut self) {
        self.action_list = None;
        self.rank_results();
    }

    /// The match marks of the visible page (`top..top + list_rows`) alone, one `Vec` per row;
    /// none without a query or under `--password`. Called wherever `top` is settled after a ranking (`refilter`, `keep_visible`).
    pub(super) fn refresh_marks(&mut self) {
        self.marks.clear();
        self.marks_top = self.top;
        if self.password || self.mode == Mode::Tools || self.query.trim().is_empty() {
            return;
        }
        let needle = split_query(self.mode, &self.query, &self.config, self.clipboard_claimed(), self.snippets_claimed())
            .map_or(self.query.as_str(), |(_, text)| text);
        let end = self.top.saturating_add(self.list_rows).min(self.results.len());
        for h in self.results.get(self.top..end).unwrap_or(&[]) {
            let name = match h.source {
                Source::App(i) => self.catalog.as_ref().and_then(|c| c.apps.get(i)).map(|e| e.name.as_str()),
                Source::Command(i) => self.catalog.as_ref().and_then(|c| c.commands.get(i)).map(String::as_str),
                // The name the row draws (`view`).
                Source::Window(i) => self.windows.get(i).map(crate::view::rows::window_title),
                // The title the row draws (`line_columns`).
                Source::Line(i) if self.columns => self.lines.get(i).and_then(|l| l.split('\t').next()),
                Source::Line(i) => self.lines.get(i).map(String::as_str),
                Source::Entry(i) => self.entries.as_ref().and_then(|e| e.items.get(i)).map(|e| e.entry.as_str()),
                Source::Proc(i) => self.procs.get(i).map(|p| p.name.as_str()),
                Source::File(i) => self.recent.as_ref().and_then(|r| r.get(i)).map(|f| f.name()),
                Source::Snippet(i) => self.snippets.get(i).map(|s| s.name.as_str()),
                _ => None,
            };
            self.marks.push(name.map(|n| self.ranker.marks(needle, n)).unwrap_or_default());
        }
    }

    /// The mode's rows. Only the catalog's ranking (All, Apps, Commands, Windows, Calc) makes a
    /// calculator row.
    fn rank_results(&mut self) {
        self.tool_chips.clear();
        self.tool_marks.clear();
        self.calc = None;
        self.timer = None;
        // `--password`: no list to rank, and a nucleo pattern built from the query would copy
        // the secret into heap buffers the drop cannot wipe.
        if self.password {
            self.results.clear();
            return;
        }
        match self.mode {
            // The query filters the list's own rows.
            Mode::Processes => self.results = self.ranker.rank_procs(&self.query, &self.procs),
            Mode::Clipboard => self.results = self.ranker.rank_clips(&self.query, &self.clips),
            // The recent files' names (none before the catalog arrives).
            Mode::Files => self.results = self.ranker.rank_files(&self.query, self.recent.as_deref().unwrap_or(&[])),
            Mode::Tools => self.rank_tools(),
            _ => self.rank_query(),
        }
    }

    /// A prefix lists only its own rows: no catalog ranking, no calculator. Else the catalog.
    fn rank_query(&mut self) {
        // Field by field, not `prefixed()`: the ranker is borrowed mutably below.
        let Some((p, text)) = split_query(self.mode, &self.query, &self.config, self.clipboard_claimed(), self.snippets_claimed()) else {
            self.rank_catalog();
            self.rows_around_the_ranking();
            return;
        };
        self.results = match p {
            Prefix::Clipboard => self.ranker.rank_clips(text, &self.clips),
            Prefix::Snippet => self.ranker.rank_snippets(text, &self.snippets),
            Prefix::Search if resolve_search(&self.config.search, &self.config.search_shortcuts, text).is_some() => {
                vec![Hit { source: Source::Search, score: u32::MAX, frecency: 0 }]
            }
            Prefix::Symbol => self.ranker.rank_symbols(text, self.config.rows.into(), self.nerd, &self.history.symbol_frecency(self.now)),
            Prefix::Shell if !text.is_empty() => vec![Hit { source: Source::Shell, score: u32::MAX, frecency: 0 }],
            _ => Vec::new(),
        };
    }

    /// Apps, commands, windows, lines, command entries and tool rows, matched against the query.
    fn rank_catalog(&mut self) {
        let (apps, commands) = match &self.catalog {
            Some(c) => (&c.apps[..], &c.commands[..]),
            None => (&[][..], &[][..]),
        };
        let (entries, entry_sources) = match &self.entries {
            Some(e) => (&e.items[..], &e.sources[..]),
            None => (&[][..], &[][..]),
        };
        // Mod+Space's typed search ranks the flat rows.
        self.tool_flat_shown = true;
        let tools = match &self.tools {
            Some(t) => t.flat().1,
            None => &[],
        };
        let q = Query {
            text: &self.query,
            mode: self.mode,
            apps,
            commands,
            windows: &self.windows,
            lines: &self.lines,
            entries,
            entry_sources,
            tools,
            history: &self.history,
            now: self.now,
        };
        self.results = self.ranker.rank(&q);
    }

    /// What the catalog's ranking gets around it: the recent files in All, `--visible N`'s cut, the
    /// calculator row.
    fn rows_around_the_ranking(&mut self) {
        if self.mode == Mode::All && self.files_on() {
            mix_into_all(&mut self.results, self.recent.as_deref().unwrap_or(&[]), &self.query);
        }
        // `--visible N`: an empty query lists the first N lines (`everything` keeps input order).
        // Empty as the ranker sees it: a blank query ("  ") holds no atom and lists every line.
        if let Some(n) = self.visible
            && self.query.trim().is_empty()
        {
            self.results.truncate(n);
        }
        self.calculator_row();
        self.timer_row();
    }

    /// The timer's row: first in the app launcher's All, with the `timer` module on.
    fn timer_row(&mut self) {
        let offered = self.timer_offered && self.mode == Mode::All && self.origin == Origin::Apps;
        self.timer = offered.then(|| timer_ask(&self.query)).flatten();
        if self.timer.is_some() {
            self.results.insert(0, Hit { source: Source::Timer, score: u32::MAX, frecency: 0 });
        }
    }

    /// Whether the `timer` module is on; the row follows at once.
    pub fn offer_timer(&mut self, on: bool) {
        self.timer_offered = on;
        self.refilter();
    }

    /// The calculator row: first in All (for a query that looks like math), alone in Calc.
    fn calculator_row(&mut self) {
        self.calc = match self.mode {
            Mode::All => evaluate(&self.query).filter(|_| looks_like_math(&self.query)),
            Mode::Calc => evaluate(&self.query),
            _ => None,
        };
        if self.calc.is_some() {
            self.results.insert(0, Hit { source: Source::Calc, score: u32::MAX, frecency: 0 });
        }
    }

    /// The Tools mode: the open level's rows (or, at the root, the flat search of a typed query),
    /// in the level's order, ranked by what is typed.
    fn rank_tools(&mut self) {
        let Some(t) = &self.tools else {
            self.results.clear();
            return;
        };
        let flat = t.at_root() && !self.query.trim().is_empty();
        if flat != self.tool_flat_shown {
            // The prepared facts are per list: another list, another facts.
            self.ranker.forget();
        }
        self.tool_flat_shown = flat;
        if !flat {
            self.build_tool_level();
        }
        let Some(t) = &self.tools else { return };
        // A prompt's one row is never filtered: what is typed is its answer.
        if t.prompting() {
            self.results = vec![Hit { source: Source::Tool(0), score: 0, frecency: 0 }];
            return;
        }
        let tools = if flat { t.flat().1 } else { &self.tool_level_hits[..] };
        let q = Query {
            text: &self.query,
            mode: Mode::Tools,
            apps: &[],
            commands: &[],
            windows: &[],
            lines: &[],
            entries: &[],
            entry_sources: &[],
            tools,
            history: &self.history,
            now: self.now,
        };
        let ranked = self.ranker.rank(&q);
        if flat && t.panel().is_some() {
            self.group_panel_search(&ranked);
        } else if let Some(b) = t.binds() {
            self.results = group_hits(&ranked, &self.tool_level, b);
        } else {
            self.results = group_choices(ranked, tools);
        }
    }

    /// The open level's rows and their search candidates, built again only when the level or the
    /// state's revision changed.
    fn build_tool_level(&mut self) {
        let Some(t) = &self.tools else { return };
        let key = (t.level(), t.rev());
        if self.tool_level_key == Some(key) {
            return;
        }
        self.tool_level_key = Some(key);
        #[cfg(test)]
        {
            self.tool_level_builds += 1;
        }
        let rows = t.rows();
        self.tool_level_hits = rows.iter().map(|r| t.hit_row(r)).collect();
        self.tool_level = rows;
    }

    /// The panel's search: the flat hits grouped by category, each with the chip it matched and the
    /// marks of its name.
    fn group_panel_search(&mut self, ranked: &[Hit]) {
        let Some(t) = &self.tools else { return };
        let tools = t.flat().1;
        let groups = group_by_category(ranked, tools, |choice| holds_every_word(&self.query, choice));
        self.tool_marks = groups
            .hits
            .iter()
            .map(|h| match h.source {
                Source::Tool(i) => tools.get(i).map(|r| self.ranker.marks(&self.query, &r.name)).unwrap_or_default(),
                _ => Vec::new(),
            })
            .collect();
        self.results = groups.hits;
        self.tool_chips = groups.chips;
    }

    /// New results, selection back on the first one. A typed character, Backspace, Ctrl+U,
    /// Ctrl+W, Tab/BackTab and a prefix jump all go through here: each one resets `moved`
    /// (2026-10-05) — the selection is on top unless the user navigated since the last
    /// query or mode change.
    pub(super) fn refilter(&mut self) {
        self.proc_lost = false;
        self.rank();
        // A new query picks the chips it matched, every other row its first.
        if let Some(t) = self.tools.as_mut() {
            t.pick_chips(&self.tool_chips);
        }
        self.selected = 0;
        self.top = 0;
        self.moved = false;
        self.refresh_marks();
    }

    /// Re-ranks. Before the user has moved the selection (`self.moved`), a catalog or window
    /// update always lands back on top (index 0): the default selection is a placeholder, not
    /// a choice, and must not survive apps outranking the window it happened to start on
    /// (2026-10-05). Once the user has moved, puts the selection back on `kept` (captured
    /// by the caller *before* replacing the list it identifies into — see
    /// `set_catalog`/`set_windows`) if it is still among the results, else 0.
    pub(super) fn refilter_keeping(&mut self, kept: Option<Identity>) {
        self.rank();
        self.selected = if self.moved {
            kept.and_then(|id| self.results.iter().position(|h| self.identity(h.source).as_ref() == Some(&id))).unwrap_or(0)
        } else {
            0
        };
        self.keep_visible();
    }

    pub(super) fn keep_visible(&mut self) {
        self.top = list::keep_visible(self.selected, self.top, self.list_rows, self.results.len());
        self.refresh_marks();
    }
}
