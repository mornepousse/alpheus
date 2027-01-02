//! `Ranker`, the matcher's scratch memory and the sort that keeps the top results.
//!
//! It also holds what a list prepares once per open.

use crate::matching::hit::Hit;
use crate::matching::mode::Mode;
use crate::matching::program::exec_program;
use crate::matching::query::Query;
use crate::matching::source::Source;
use nucleo_matcher::pattern::Pattern;
use nucleo_matcher::{Config, Matcher, Utf32Str};
use std::cmp::Ordering;
use std::collections::HashMap;

mod prepare;
mod rank_catalog;
mod rank_lists;

use prepare::{build_class_index, entry_frecency, lookup_class, name_ranks, order_by_frecency, tool_frecency};

/// Scores within one bucket (one matched character's worth, nucleo's
/// SCORE_MATCH) count as equal: frecency decides between them.
pub const SCORE_BUCKET: u32 = 16;
/// An app whose own name matches outranks one matched by a generic name,
/// keywords or a binary (two buckets).
pub const NAME_BONUS: u32 = 2 * SCORE_BUCKET;
/// Most hits returned (the event loop never sorts more for the view).
pub const MAX_RESULTS: usize = 500;

/// Owns the nucleo Matcher and scratch buffers: created at open, dropped at close.
pub struct Ranker {
    matcher: Matcher,
    buf: Vec<char>,
    /// What does not depend on the query, computed at the first `rank` and
    /// again after `forget`: a keystroke never walks the history for 20,000
    /// commands nor matches every window against every app.
    prepared: Option<Prepared>,
    /// How many times the whole `Prepared` (catalog + windows) was computed from scratch
    /// (tests only).
    #[cfg(test)]
    pub(super) preparations: usize,
    /// How many times only the window → app links were refreshed, catalog kept (tests only).
    #[cfg(test)]
    pub(super) window_preparations: usize,
}

/// Per-list facts, indexed like the lists of the `Query` they came from. Windows are tracked
/// separately from the catalog (apps, commands, lines): a title change, or a window opening
/// or closing, is common while the launcher is open and must not re-walk the history or
/// re-sort thousands of commands (`Ranker::forget_windows`).
pub(super) struct Prepared {
    /// Lengths of apps, commands, lines and entries, and `now`: a mismatch recomputes the
    /// catalog (a stale fact never indexes out of range).
    catalog_key: (usize, usize, usize, usize, usize, u64),
    /// Last length the window facts were built for; a mismatch refreshes them even without
    /// an explicit `forget_windows` (the same "never a stale index" guarantee as the catalog).
    windows_len: usize,
    /// Set by `forget_windows`: refreshed at the next `rank` even though the length matches
    /// (a window's title changed, not its count).
    windows_stale: bool,
    app_frecency: Vec<u32>,
    /// Binary of each app's Exec (`exec_program`).
    programs: Vec<Option<String>>,
    command_frecency: Vec<u32>,
    /// Position of each app/command/line in case-insensitive name order (ties by index):
    /// precomputed once so the per-keystroke comparator compares integers, never names.
    app_name_rank: Vec<u32>,
    command_name_rank: Vec<u32>,
    line_name_rank: Vec<u32>,
    entry_frecency: Vec<u32>,
    entry_name_rank: Vec<u32>,
    tool_frecency: Vec<u32>,
    tool_name_rank: Vec<u32>,
    /// Apps, then commands, in empty-query order (frecency desc, name, index): built once per
    /// catalog so an empty query is a slice of this, not a fresh sort.
    apps_empty_order: Vec<u32>,
    commands_empty_order: Vec<u32>,
    /// Lower-folded id/last-segment/StartupWMClass/program → first app with that key, built
    /// once from the apps (depends on apps alone, kept across a window-only refresh): the
    /// window → app link is then one lookup per window, not a scan of every app.
    class_index: HashMap<String, usize>,
    /// `app_for_window` of each window, via `class_index`.
    window_apps: Vec<Option<usize>>,
    window_name_rank: Vec<u32>,
}

impl Prepared {
    pub(super) fn new(q: &Query) -> Prepared {
        let (app_map, command_map) = q.history.frecency_maps(q.now);
        let app_frecency: Vec<u32> = q.apps.iter().map(|e| app_map.get(e.id.as_str()).copied().unwrap_or(0)).collect();
        let programs: Vec<Option<String>> = q.apps.iter().map(|e| exec_program(&e.exec)).collect();
        let command_frecency: Vec<u32> = q.commands.iter().map(|c| command_map.get(c.as_str()).copied().unwrap_or(0)).collect();
        let app_name_rank = name_ranks(q.apps.len(), |i| q.apps[i].name.as_str());
        let command_name_rank = name_ranks(q.commands.len(), |i| q.commands[i].as_str());
        let line_name_rank = name_ranks(q.lines.len(), |i| q.lines[i].as_str());
        let entry_frecency = entry_frecency(q);
        let entry_name_rank = name_ranks(q.entries.len(), |i| q.entries[i].entry.as_str());
        let tool_frecency = tool_frecency(q);
        let tool_name_rank = name_ranks(q.tools.len(), |i| q.tools[i].name.as_str());
        let apps_empty_order = order_by_frecency(q.apps.len(), &app_frecency, &app_name_rank);
        let commands_empty_order = order_by_frecency(q.commands.len(), &command_frecency, &command_name_rank);
        let class_index = build_class_index(q.apps, &programs);
        let window_apps: Vec<Option<usize>> = q.windows.iter().map(|w| lookup_class(&class_index, &w.class)).collect();
        let window_name_rank = name_ranks(q.windows.len(), |i| q.windows[i].title.as_str());
        Prepared {
            catalog_key: (q.apps.len(), q.commands.len(), q.lines.len(), q.entries.len(), q.tools.len(), q.now),
            windows_len: q.windows.len(),
            windows_stale: false,
            app_frecency,
            programs,
            command_frecency,
            app_name_rank,
            command_name_rank,
            line_name_rank,
            entry_frecency,
            entry_name_rank,
            tool_frecency,
            tool_name_rank,
            apps_empty_order,
            commands_empty_order,
            class_index,
            window_apps,
            window_name_rank,
        }
    }

    /// Only the window → app links and their name order, reusing `class_index` (apps did not
    /// change): a title edit or a window opening/closing never re-walks the history.
    fn refresh_windows(&mut self, q: &Query) {
        self.window_apps = q.windows.iter().map(|w| lookup_class(&self.class_index, &w.class)).collect();
        self.window_name_rank = name_ranks(q.windows.len(), |i| q.windows[i].title.as_str());
        self.windows_len = q.windows.len();
        self.windows_stale = false;
    }

    /// Whether a window's class links it to an installed app. The class is the client's own
    /// word, so the link finds the window and never lends it the app's standing.
    fn window_is_linked(&self, i: usize) -> bool {
        self.window_apps[i].is_some()
    }
}

/// An id without ".desktop", then its last dot-segment ("org.gnome.Nautilus.desktop" →
/// "org.gnome.Nautilus" → "Nautilus"): shared by `build_class_index` and `app_for_window`,
/// which must agree on exactly the same two candidate keys.
pub(super) fn id_and_last(id: &str) -> (&str, &str) {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    let last = id.rsplit('.').next().unwrap_or(id);
    (id, last)
}

impl Default for Ranker {
    fn default() -> Ranker {
        Ranker::new()
    }
}

/// Window, App, Tool, Entry, Command, Line: the order between kinds at equal score and frecency.
pub(super) fn kind(s: Source) -> u8 {
    match s {
        Source::Window(_) => 0,
        Source::App(_) => 1,
        Source::Tool(_) => 2,
        Source::Entry(_) => 3,
        Source::Command(_) => 4,
        Source::Line(_) => 5,
        Source::Calc => 6,
        Source::Timer
        | Source::Search
        | Source::Symbol(_)
        | Source::Shell
        | Source::Clip(_)
        | Source::ClipClear
        | Source::Proc(_)
        | Source::File(_)
        | Source::Snippet(_) => 7,
    }
}

pub(super) fn index(s: Source) -> usize {
    match s {
        Source::App(i)
        | Source::Window(i)
        | Source::Command(i)
        | Source::Line(i)
        | Source::Entry(i)
        | Source::Tool(i)
        | Source::Clip(i)
        | Source::Proc(i)
        | Source::File(i)
        | Source::Snippet(i) => i,
        Source::Symbol(row) => row.en as usize,
        Source::Calc | Source::Timer | Source::Search | Source::Shell | Source::ClipClear => 0,
    }
}

/// Case-insensitive order without allocating (the tests' reference order).
#[cfg(test)]
pub(super) fn cmp_ci(a: &str, b: &str) -> Ordering {
    a.chars().flat_map(char::to_lowercase).cmp(b.chars().flat_map(char::to_lowercase))
}

/// The text a hit sorts by after score, frecency and kind.
pub(super) fn name<'a>(q: &Query<'a>, s: Source) -> &'a str {
    match s {
        Source::App(i) => &q.apps[i].name,
        Source::Window(i) => &q.windows[i].title,
        Source::Command(i) => &q.commands[i],
        Source::Line(i) => &q.lines[i],
        Source::Entry(i) => &q.entries[i].entry,
        Source::Tool(i) => &q.tools[i].name,
        Source::Calc
        | Source::Timer
        | Source::Search
        | Source::Symbol(_)
        | Source::Shell
        | Source::Clip(_)
        | Source::ClipClear
        | Source::Proc(_)
        | Source::File(_)
        | Source::Snippet(_) => "",
    }
}

impl Ranker {
    pub fn new() -> Ranker {
        Ranker {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
            prepared: None,
            #[cfg(test)]
            preparations: 0,
            #[cfg(test)]
            window_preparations: 0,
        }
    }

    /// The catalog changed (a scan arrived): every per-list fact, windows included, is
    /// computed again at the next `rank`.
    pub fn forget(&mut self) {
        self.prepared = None;
    }

    /// Only the windows changed (one opened or closed, a title changed): the window → app
    /// links and their name order are refreshed at the next `rank`, the app and command
    /// frecency (already computed from up to 24,000 catalog entries) are kept.
    pub fn forget_windows(&mut self) {
        if let Some(p) = &mut self.prepared {
            p.windows_stale = true;
        }
    }

    pub(crate) fn score(&mut self, p: &Pattern, text: &str) -> Option<u32> {
        p.score(Utf32Str::new(text, &mut self.buf), &mut self.matcher)
    }

    /// How many times the whole `Prepared` was computed (tests outside this module).
    #[cfg(test)]
    pub fn preparations(&self) -> usize {
        self.preparations
    }

    fn matching(&mut self, q: &Query, pr: &Prepared, p: &Pattern) -> Vec<Hit> {
        let mut hits = Vec::new();
        let wants_apps = matches!(q.mode, Mode::All | Mode::Apps);
        if matches!(q.mode, Mode::All | Mode::Windows) {
            self.window_hits(q, pr, p, &mut hits);
        }
        if wants_apps {
            for (i, e) in q.apps.iter().enumerate() {
                if let Some(score) = self.app_score(p, e, pr.programs[i].as_deref()) {
                    hits.push(Hit { source: Source::App(i), score, frecency: pr.app_frecency[i] });
                }
            }
        }
        // Command-source entries, in All only: a prefix leaves All, so none shows
        // behind one. A hit on the entry ranks as is; a hit that needs the path — scored on the whole
        // line, so "captures zone" finds "Captures · Zone" — ranks below every other hit.
        let mut path_hits = Vec::new();
        if q.mode == Mode::All {
            for (i, e) in q.entries.iter().enumerate() {
                let frecency = pr.entry_frecency[i];
                if let Some(score) = self.score(p, &e.entry) {
                    hits.push(Hit { source: Source::Entry(i), score, frecency });
                } else if e.path.is_some()
                    && let Some(score) = self.score(p, &e.line)
                {
                    path_hits.push(Hit { source: Source::Entry(i), score, frecency });
                }
            }
        }
        // Tool rows: in All on a typed query, and alone in the Tools mode. A hit on the
        // name ranks as is; one that needs the category ranks below every other hit.
        if matches!(q.mode, Mode::All | Mode::Tools) {
            for (i, t) in q.tools.iter().enumerate() {
                let frecency = pr.tool_frecency[i];
                if let Some(score) = self.score(p, &t.name) {
                    hits.push(Hit { source: Source::Tool(i), score, frecency });
                } else if !t.path_text.is_empty()
                    && let Some(score) = self.score(p, &t.path_text)
                {
                    path_hits.push(Hit { source: Source::Tool(i), score, frecency });
                }
            }
        }
        if q.mode == Mode::Commands {
            for (i, c) in q.commands.iter().enumerate() {
                if let Some(score) = self.score(p, c) {
                    hits.push(Hit { source: Source::Command(i), score, frecency: pr.command_frecency[i] });
                }
            }
        }
        if q.mode == Mode::Script {
            for (i, l) in q.lines.iter().enumerate() {
                if let Some(score) = self.score(p, l) {
                    hits.push(Hit { source: Source::Line(i), score, frecency: 0 });
                }
            }
        }
        let mut ranked = finish(hits, q, pr);
        if !path_hits.is_empty() {
            ranked.extend(finish(path_hits, q, pr));
        }
        ranked
    }
}

/// Sorts (score bucket desc, a name typed in full first, frecency desc, kind, name, index) and
/// keeps only the top `MAX_RESULTS`: `select_nth_unstable_by` partitions the top results, then
/// only those are sorted — the comparator never calls `cmp_ci` or the typed-whole check itself
/// (both precomputed once per hit, not once per comparison), and the result is rebuilt into a
/// right-sized `Vec` (never keeps a catalog-sized allocation around).
pub(super) fn finish(hits: Vec<Hit>, q: &Query, pr: &Prepared) -> Vec<Hit> {
    // A name typed whole ("ls") comes before the longer names it also matches ("lsblk",
    // however often used) within its bucket.
    let typed = q.text.trim();
    let exact: Vec<bool> = hits.iter().map(|h| is_exact(q, h.source, typed)).collect();
    // The kind order, doubled so a window linked to an app by its class falls just after the
    // App row when everything else ties (a better score of its own title still ranks it first).
    let rank_kind = |s: Source| match s {
        Source::Window(i) if pr.window_is_linked(i) => kind(Source::App(0)) * 2 + 1,
        _ => kind(s) * 2,
    };
    let name_rank = |s: Source| -> u32 {
        match s {
            Source::App(i) => pr.app_name_rank[i],
            Source::Window(i) => pr.window_name_rank[i],
            Source::Command(i) => pr.command_name_rank[i],
            Source::Line(i) => pr.line_name_rank[i],
            Source::Entry(i) => pr.entry_name_rank[i],
            // The Tools mode keeps the level's order between equal hits (the index decides).
            Source::Tool(_) if q.mode == Mode::Tools => 0,
            Source::Tool(i) => pr.tool_name_rank[i],
            Source::Calc
            | Source::Timer
            | Source::Search
            | Source::Symbol(_)
            | Source::Shell
            | Source::Clip(_)
            | Source::ClipClear
            | Source::Proc(_)
            | Source::File(_)
            | Source::Snippet(_) => 0,
        }
    };
    let cmp = |&ia: &usize, &ib: &usize| -> Ordering {
        let (a, b) = (hits[ia], hits[ib]);
        (b.score / SCORE_BUCKET)
            .cmp(&(a.score / SCORE_BUCKET))
            .then_with(|| exact[ib].cmp(&exact[ia]))
            .then(b.frecency.cmp(&a.frecency))
            .then(rank_kind(a.source).cmp(&rank_kind(b.source)))
            .then_with(|| name_rank(a.source).cmp(&name_rank(b.source)))
            .then(index(a.source).cmp(&index(b.source)))
    };
    let mut order: Vec<usize> = (0..hits.len()).collect();
    if order.len() > MAX_RESULTS {
        order.select_nth_unstable_by(MAX_RESULTS, cmp);
        order.truncate(MAX_RESULTS);
    }
    order.sort_by(cmp);
    order.into_iter().map(|i| hits[i]).collect()
}

/// Whether `s`'s own name is `typed`, case- and accent-folded the way nucleo's Smart
/// normalization treats a needle without accents ("cafe" typed whole matches "Café"). A
/// window's name is its title: its class never stands for the app's name.
pub(super) fn is_exact(q: &Query, s: Source, typed: &str) -> bool {
    match s {
        Source::Window(i) => folded_eq(&q.windows[i].title, typed),
        _ => folded_eq(name(q, s), typed),
    }
}

pub(super) fn folded_eq(a: &str, b: &str) -> bool {
    a.chars().map(fold).eq(b.chars().map(fold))
}

/// Case- and accent-fold a character the way nucleo's `Normalization::Smart` +
/// `CaseMatching::Smart` do once both apply (`chars::normalize` then `chars::to_lower_case`),
/// so `é` and `e` compare equal here exactly as they do inside the matcher.
pub(super) fn fold(c: char) -> char {
    // ASCII is what a keystroke compares: `normalize` leaves it alone and the case-folding of
    // `to_lower_case` is a binary search in a table for every character, ASCII included.
    if c.is_ascii() { c.to_ascii_lowercase() } else { nucleo_matcher::chars::to_lower_case(nucleo_matcher::chars::normalize(c)) }
}
