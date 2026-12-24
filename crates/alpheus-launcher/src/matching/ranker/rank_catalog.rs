//! What `Ranker::rank` does for a `Query`: the per-list facts, the empty query, the app and window scores.

use crate::matching::hit::Hit;
use crate::matching::mode::Mode;
use crate::matching::query::Query;
use crate::matching::ranker::{MAX_RESULTS, NAME_BONUS, Prepared, Ranker};
use crate::matching::source::Source;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};

impl Ranker {
    pub fn rank(&mut self, q: &Query) -> Vec<Hit> {
        // The calculator, clipboard and kill-list modes list nothing of the catalog: their rows are the model's.
        if matches!(q.mode, Mode::Calc | Mode::Clipboard | Mode::Processes) {
            return Vec::new();
        }
        let catalog_key = (q.apps.len(), q.commands.len(), q.lines.len(), q.entries.len(), q.tools.len(), q.now);
        let mut prepared = match self.prepared.take() {
            Some(p) if p.catalog_key == catalog_key => p,
            _ => {
                #[cfg(test)]
                {
                    self.preparations += 1;
                }
                Prepared::new(q)
            }
        };
        if prepared.windows_stale || prepared.windows_len != q.windows.len() {
            #[cfg(test)]
            {
                self.window_preparations += 1;
            }
            prepared.refresh_windows(q);
        }
        // Commands mode with non-blank text that contains whitespace ("git log") is text the
        // model runs through the shell (`model/choose/mod.rs`'s `primary`/`secondary`), never a command to
        // pick: nothing here would be meaningful to select, so nothing is ranked
        // (a feedback round). A blank/whitespace-only query ("", "  ") is still the
        // empty-query case below: there is no typed text to run either way (`shell`'s own
        // `trim().is_empty()` check), so it keeps listing every command.
        let mut hits = if q.mode == Mode::Commands && !q.text.trim().is_empty() && q.text.contains(char::is_whitespace) {
            Vec::new()
        } else {
            let pattern = if q.mode == Mode::Script {
                // dmenu lines are plain text: "!", "^", "'" and "$" are
                // characters to find, not fzf operators.
                Pattern::new(q.text, CaseMatching::Smart, Normalization::Smart, AtomKind::Fuzzy)
            } else {
                Pattern::parse(q.text, CaseMatching::Smart, Normalization::Smart)
            };
            if pattern.atoms.is_empty() { self.everything(q, &prepared) } else { self.matching(q, &prepared, &pattern) }
        };
        self.prepared = Some(prepared);
        hits.truncate(MAX_RESULTS);
        // Many windows open can make `hits` grow past MAX_RESULTS before the truncate above
        // (`everything()`'s windows loop lists every one, uncapped): nothing resident should
        // keep that backing allocation past this call.
        hits.shrink_to_fit();
        hits
    }

    /// Empty query: apps (or commands) by frecency then name first — sliced from `Prepared`'s
    /// precomputed order (O(results shown), not a fresh sort) — then open windows in the
    /// compositor's order (2026-10-05: an empty query is about what you launch most, not
    /// about what happens to be open right now), or the dmenu lines as given.
    pub(in crate::matching) fn everything(&self, q: &Query, pr: &Prepared) -> Vec<Hit> {
        let mut hits = Vec::new();
        if matches!(q.mode, Mode::All | Mode::Apps) {
            // The final `rank` truncates to MAX_RESULTS anyway: never build more of the
            // precomputed order than could survive that truncation. In All, windows are
            // appended next and are never themselves capped (there are rarely many open at
            // once): a catalog larger than MAX_RESULTS must leave them room, or they would be
            // the ones cut off that final truncation, coming after apps in the list.
            let reserved_for_windows = if q.mode == Mode::All { q.windows.len() } else { 0 };
            let remaining = MAX_RESULTS.saturating_sub(hits.len()).saturating_sub(reserved_for_windows);
            hits.extend(pr.apps_empty_order.iter().take(remaining).map(|&i| {
                let i = i as usize;
                Hit { source: Source::App(i), score: 0, frecency: pr.app_frecency[i] }
            }));
        }
        if matches!(q.mode, Mode::All | Mode::Windows) {
            for i in 0..q.windows.len() {
                hits.push(Hit { source: Source::Window(i), score: 0, frecency: 0 });
            }
        }
        match q.mode {
            Mode::Commands => {
                let remaining = MAX_RESULTS.saturating_sub(hits.len());
                hits.extend(pr.commands_empty_order.iter().take(remaining).map(|&i| {
                    let i = i as usize;
                    Hit { source: Source::Command(i), score: 0, frecency: pr.command_frecency[i] }
                }));
            }
            Mode::Script => {
                let remaining = MAX_RESULTS.saturating_sub(hits.len());
                hits.extend((0..q.lines.len()).take(remaining).map(|i| Hit { source: Source::Line(i), score: 0, frecency: 0 }));
            }
            // The Tools mode lists its level in the level's order: nothing is ranked on an empty query.
            Mode::Tools => {
                hits.extend((0..q.tools.len()).take(MAX_RESULTS).map(|i| Hit { source: Source::Tool(i), score: 0, frecency: 0 }));
            }
            Mode::All | Mode::Apps | Mode::Windows | Mode::Calc | Mode::Clipboard | Mode::Processes | Mode::Files => {}
        }
        hits
    }

    /// max(s(name) + NAME_BONUS, s(generic name), s(each of the keywords), s(binary)).
    pub(super) fn app_score(&mut self, p: &Pattern, e: &DesktopEntry, program: Option<&str>) -> Option<u32> {
        let mut best = self.score(p, &e.name).map(|s| s + NAME_BONUS);
        let others = e.generic_name.iter().chain(e.keywords.iter()).map(String::as_str).chain(program);
        for text in others {
            best = best.max(self.score(p, text));
        }
        best
    }

    /// The window rows that match: by title, by class, or through the app the class names.
    pub(super) fn window_hits(&mut self, q: &Query, pr: &Prepared, p: &Pattern, hits: &mut Vec<Hit>) {
        for (i, w) in q.windows.iter().enumerate() {
            let mut score = self.score(p, &w.title);
            let class = self.score(p, &w.class);
            if let Some(a) = pr.window_apps[i] {
                // A class that names an app (the client's own choice) finds the window through
                // the app's score, name included, and never above it: the class lifts the
                // window no higher than the app's row (decisions.md, "A window's class never
                // stands for its app"). Its own title may still score better.
                let app = self.app_score(p, &q.apps[a], pr.programs[a].as_deref());
                score = score.max(app.map_or(class, |s| class.map(|c| c.min(s)))).max(app);
            } else {
                score = score.max(class);
            }
            if let Some(score) = score {
                hits.push(Hit { source: Source::Window(i), score, frecency: 0 });
            }
        }
    }
}
