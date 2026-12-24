//! Matching and ranking: `nucleo-matcher` (fzf scoring, smart case, Unicode folding), then frecency
//! from the history. Pure: the lists come in through `Query`, the hits go out as indices. The `Ranker`
//! owns the matcher's scratch memory, built at open and dropped at close.

use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::launcher::source_config::SourceConfig;
use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::desktop::exec_context::{ExecContext, exec_argv};
use alpheus_launcher_kit::processes::proc_row::ProcRow;
use alpheus_launcher_kit::sources::source_entry::SourceEntry;
use alpheus_launcher_kit::symbols;
use alpheus_launcher_kit::symbols::row::Row;
use alpheus_launcher_kit::usage::history::History;
use alpheus_launcher_kit::usage::keys::source_id;
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod ranker;
mod symbol_rank;
pub use ranker::Ranker;
#[cfg(test)]
use ranker::{Prepared, finish, folded_eq, index, is_exact, kind, name};
#[cfg(test)]
use ranker::{cmp_ci, id_and_last};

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

/// Index into the catalog's apps/commands, the window list, or the dmenu lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    App(usize),
    Window(usize),
    Command(usize),
    Line(usize),
    /// A command-source entry: an index into `Query::entries`.
    Entry(usize),
    /// The calculator's row (`Launcher::calc` holds its answer): first in All and alone in Calc.
    Calc,
    /// The `?` prefix's one row (`Launcher::prefixed` holds its text): the web search.
    Search,
    /// A symbol row (`:`): a row of the symbol tables and the language that matched it.
    Symbol(Row),
    /// The `$` prefix's one row: run the text in a shell.
    Shell,
    /// A clipboard history row (`"`): an index into the model's `clips`.
    Clip(usize),
    /// The history's last row: forget everything unpinned (asks first).
    ClipClear,
    /// A tool row: an index into `Query::tools`.
    Tool(usize),
    /// A process row of the kill list: an index into the model's `procs`.
    Proc(usize),
    /// A recent file or folder: an index into the catalog's `files`.
    File(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub source: Source,
    pub score: u32,
    pub frecency: u32,
}

/// Scores within one bucket (one matched character's worth, nucleo's
/// SCORE_MATCH) count as equal: frecency decides between them.
pub const SCORE_BUCKET: u32 = 16;
/// An app whose own name matches outranks one matched by a generic name,
/// keywords or a binary (two buckets).
pub const NAME_BONUS: u32 = 2 * SCORE_BUCKET;
/// Most hits returned (the event loop never sorts more for the view).
pub const MAX_RESULTS: usize = 500;

/// One candidate of the Tools search: an entry (or `Entry · Choice`), the text its category adds,
/// and its history key (empty: nothing to rank by frecency, a category or a dynamic choice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolHitRow {
    pub name: String,
    /// `<category> <name>`, or empty without a category: scored only when the name itself missed.
    pub path_text: String,
    pub key: String,
    /// A choice of the flat search: the index of its entry's row in the same list and the choice's
    /// index among the entry's. The Tools search keeps it right after its entry (`group_choices`),
    /// the panel's folds it into its entry (`group_by_category`).
    pub parent: Option<(usize, usize)>,
    /// Its category (an index into the catalog's), none for a root entry: the panel's search
    /// groups by it.
    pub category: Option<usize>,
}

/// The Super+X panel's search results: one hit per entry, grouped by category, and the choice a
/// hit picked for each entry it names, (entry row, choice).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolGroups {
    pub hits: Vec<Hit>,
    pub chips: Vec<(usize, usize)>,
}

pub struct Query<'a> {
    /// Prefix already stripped.
    pub text: &'a str,
    pub mode: Mode,
    pub apps: &'a [DesktopEntry],
    pub commands: &'a [String],
    pub windows: &'a [Toplevel],
    pub lines: &'a [String],
    /// Command-source entries: matched in All only, on a typed query.
    pub entries: &'a [SourceEntry],
    /// Their sources (`SourceEntry::source` indexes it): the names key the frecency.
    pub entry_sources: &'a [SourceConfig],
    /// Tool rows: matched in All on a typed query, and alone in the Tools mode.
    pub tools: &'a [ToolHitRow],
    pub history: &'a History,
    pub now: u64,
}

/// The panel's search (docs/features/tools-menu.md, "The command panel"): the Tools search's
/// `ranked` hits with each choice folded into its entry, each entry once where its best hit ranks;
/// then grouped by category, the groups in the order of their best hit, the entries of a group in
/// rank order. A choice picks its chip, the best-ranked one of its entry, only when `found` (the
/// query, `holds_every_word`) finds the choice's own text: a hit on `Entry · choice` that needs the
/// entry's name (`sh` across `Network scan · Host…`) picks nothing.
pub fn group_by_category(ranked: &[Hit], tools: &[ToolHitRow], mut found: impl FnMut(&str) -> bool) -> ToolGroups {
    let tool = |h: &Hit| match h.source {
        Source::Tool(i) => tools.get(i).map(|t| (i, t)),
        _ => None,
    };
    let mut seen = vec![false; tools.len()];
    let mut entries: Vec<(Option<usize>, Hit)> = Vec::new();
    let mut chips = Vec::new();
    for h in ranked {
        let Some((i, t)) = tool(h) else { continue };
        let row = t.parent.map_or(i, |(p, _)| p);
        if let Some((p, k)) = t.parent
            && !chips.iter().any(|&(e, _)| e == p)
            && choice_text(t, tools.get(p)).is_some_and(&mut found)
        {
            chips.push((p, k));
        }
        if let Some(done) = seen.get_mut(row)
            && !*done
        {
            *done = true;
            entries.push((tools.get(row).and_then(|t| t.category), Hit { source: Source::Tool(row), ..*h }));
        }
    }
    // Groups in the order their first entry comes: the order of their best hit.
    let mut groups: Vec<Option<usize>> = Vec::new();
    for (c, _) in &entries {
        if !groups.contains(c) {
            groups.push(*c);
        }
    }
    let hits = groups.iter().flat_map(|g| entries.iter().filter(move |(c, _)| c == g).map(|(_, h)| *h)).collect();
    ToolGroups { hits, chips }
}

/// Whether `query` has a word and each of its words is in `text` as it stands, whatever the case:
/// what picks a chip (a fuzzy match scattered over a choice would pick one the user did not name).
pub fn holds_every_word(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| text.contains(&w.to_lowercase()))
}

/// A choice row's own text: its name past its entry's and the ` · ` the flat search joins them with
/// (`ToolsState::build_flat`).
fn choice_text<'a>(choice: &'a ToolHitRow, entry: Option<&ToolHitRow>) -> Option<&'a str> {
    choice.name.strip_prefix(entry?.name.as_str())?.strip_prefix(" · ")
}

/// The Tools search's hits with each choice moved right after its entry when the entry is among
/// them, the choices of one entry in their own order; a choice whose entry missed keeps its place.
pub fn group_choices(ranked: Vec<Hit>, tools: &[ToolHitRow]) -> Vec<Hit> {
    let parent = |h: &Hit| match h.source {
        Source::Tool(i) => tools.get(i).and_then(|t| t.parent).map(|(p, _)| p),
        _ => None,
    };
    if !ranked.iter().any(|h| parent(h).is_some()) {
        return ranked;
    }
    // The rank of each entry among the hits: a choice sorts on its entry's, after it.
    let mut rank_of = vec![None; tools.len()];
    for (r, h) in ranked.iter().enumerate() {
        if let Source::Tool(i) = h.source
            && let Some(slot) = rank_of.get_mut(i)
        {
            *slot = Some(r);
        }
    }
    let mut keyed: Vec<((usize, bool, usize), Hit)> = ranked
        .into_iter()
        .enumerate()
        .map(|(r, h)| match parent(&h).and_then(|p| rank_of.get(p).copied().flatten()) {
            Some(anchor) => ((anchor, true, r), h),
            None => ((r, false, r), h),
        })
        .collect();
    keyed.sort_unstable_by_key(|(k, _)| *k);
    keyed.into_iter().map(|(_, h)| h).collect()
}

/// First app whose StartupWMClass, id without ".desktop", last dot-segment of
/// that id, or Exec program basename equals `class` case-insensitively (full Unicode case
/// folding, not just ASCII: a class in Cyrillic or accented Latin still matches).
#[cfg(test)]
pub fn app_for_window(apps: &[DesktopEntry], class: &str) -> Option<usize> {
    if class.is_empty() {
        return None;
    }
    let eq = |a: &str| cmp_ci(a, class) == Ordering::Equal;
    apps.iter().position(|e| {
        let (id, last) = id_and_last(&e.id);
        e.startup_wm_class.as_deref().is_some_and(eq) || eq(id) || eq(last) || exec_program(&e.exec).is_some_and(|p| eq(&p))
    })
}

/// Full path of a $PATH command, the first of `path_dirs` where it is an actual file ("btop"
/// → the first ".../btop" found); None when it is not there (removed since the scan, or
/// `path_dirs` not known yet — the preview then falls back to naming $PATH alone). Resolved
/// at preview time, not kept: the catalog's `commands` are names only.
pub fn command_path(path_dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    path_dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// Basename of the first argv word of an Exec value ("env FOO=1 bar" →
/// "env"), through `exec_argv`'s own quoting (single quotes, a backslash
/// outside quotes, field codes) rather than a hand-rolled subset of it: a
/// name and icon are never relevant to just naming the program, so an
/// empty/absent placeholder context stands in for the real one.
pub fn exec_program(exec: &str) -> Option<String> {
    let ctx = ExecContext { name: "", icon: None, path: Path::new("") };
    let word = exec_argv(exec, &ctx).ok()?.into_iter().next()?;
    let base = word.rsplit('/').next().unwrap_or("");
    (!base.is_empty()).then_some(base.to_string())
}

#[cfg(test)]
mod symbol_timing;
#[cfg(test)]
mod tests;
