//! `Launcher`, the launcher's state and every key rule, pure.
//!
//! It holds the query, the mode and its prefixes, the
//! selection and the visible results, what Enter and Ctrl+Enter activate. Wayland feeds it keys and
//! applies the `Outcome`; nothing here touches the session.

use crate::files::preview::preview_content::PreviewContent;
use crate::files::preview::preview_state::PreviewState;
use crate::matching::hit::Hit;
use crate::matching::mode::Mode;
use crate::matching::query::Query;
use crate::matching::ranker::Ranker;
use crate::matching::source::Source;
use crate::matching::timer_query::{TimerAsk, timer_ask};
use crate::matching::tool_groups::{group_by_category, holds_every_word};
use crate::matching::tool_hit_row::{ToolHitRow, group_choices};
use crate::prefix::{self, Prefix, resolve_search, search_url};
use crate::state::action_list::ActionList;
use crate::state::activation::Activation;
use crate::state::clip_edit::ClipEdit;
use crate::state::file_action::FileAction;
use crate::state::origin::Origin;
use crate::state::outcome::Outcome;
use crate::tools::binds::{Binds, group_hits};
use crate::tools::catalog::Catalog as ToolsCatalog;
use crate::tools::catalog::clip::Clip;
use crate::tools::nav::ToolsState;
use crate::tools::nav::job::Job;
use crate::tools::nav::level::Level;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::step::Step;
use crate::tools::nav::tool_row::ToolRow;
use crate::tools::panel::recent::{RECENT_MAX, recent_entries};
use alpheus_bar::launch::confirm;
use alpheus_bar::widgets::list;
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_config::launcher::snippets::Snippet;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::scrub::wipe;
use alpheus_launcher_kit::calc::evaluate::{Calc, evaluate, looks_like_math};
use alpheus_launcher_kit::clipboard::history::MAX_PINS;
use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use alpheus_launcher_kit::processes::proc_row::ProcRow;
use alpheus_launcher_kit::processes::sig::Sig;
use alpheus_launcher_kit::processes::signal_error::SignalError;
use alpheus_launcher_kit::scan::catalog::Catalog;
use alpheus_launcher_kit::snippets::expand_now;
use alpheus_launcher_kit::sources::entries::Entries;
use alpheus_launcher_kit::symbols;
use alpheus_launcher_kit::symbols::row::Row;
use alpheus_launcher_kit::symbols::set::Set;
use alpheus_launcher_kit::usage::history::History;
use alpheus_launcher_kit::usage::keys::{source_key, symbol_key};
use alpheus_surface::keys::key::Key;
use std::path::PathBuf;
use std::time::Instant;

mod choose;
pub(crate) mod files;
mod keys;
mod processes;
mod rank;
mod session;
mod tool_from_all;
mod tool_menu;
mod tool_panel;
mod tools;

use files::Recall;
use session::query::split_query;

/// A `Source`'s stable identity (`Launcher::identity`), private: how the selection survives a
/// refilter without pinning it to an index that a reshuffle can hand to a different item.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Identity {
    Window(String),
    App(String),
    Command(String),
    Line(usize),
    /// Its history key (`source_key`): the source's name and the whole line.
    Entry(String),
    Calc,
    Timer,
    /// The prefix rows have one position each: nothing to carry across a refilter.
    Search,
    Symbol(Set, u32),
    Shell,
    /// A history row by its entry's id: the row's place changes when rows go.
    Clip(u64),
    /// A tool row by its identity in the catalog.
    Tool(RowId),
    /// A kill-list row by its pid and start time: the sort moves rows, the pair stays, and a pid
    /// reused since the last read is another process.
    Proc(i32, u64),
    /// A recent file by its path.
    File(String),
    /// A user snippet by its position in `snippets.toml` (immutable during one open).
    Snippet(usize),
}

pub struct Launcher {
    pub config: LauncherConfig,
    pub mode: Mode,
    pub query: String,
    pub selected: usize,
    /// The card's picked action for the row it was picked on (`card_action`).
    card_pick: Option<(Source, usize)>,
    /// First visible result row.
    pub top: usize,
    /// Shown on the help line in the error style until the next key.
    pub message: Option<String>,
    pub prompt: Option<String>,
    /// Changed only through `set_catalog`: assigning it directly would leave the ranker's
    /// per-catalog facts (and the selection) stale — same reason as `windows` below.
    pub catalog: Option<Catalog>,
    /// Command-source entries: None until the scan delivers them (never with no
    /// source configured). Changed only through `set_entries`, for the reason `catalog` is.
    pub entries: Option<Entries>,
    /// The recent files: None until the scan delivers them (never with `recent_files` at 0 or
    /// outside the app launcher). Changed only through `set_recent`, for the reason `entries` is.
    pub recent: Option<Vec<RecentFile>>,
    /// Quick Look: on or off, and the one file loaded; `None` until first turned on, dropped when off.
    pub preview: Option<PreviewState>,
    /// Ctrl+K's list of the selected file or symbol row, while it is open.
    pub action_list: Option<ActionList>,
    /// The query history's file, set at open only with `query_history` above 0 (`queries::path_for`).
    pub queries_path: Option<PathBuf>,
    /// Ctrl+R's sheet of the kept searches, while it is open.
    pub recall: Option<Recall>,
    /// `$HOME`, shown as `~` in a file's folder line; set by the host at open.
    pub home: Option<String>,
    /// Changed only through `set_windows`: a direct assignment skips `ranker.forget_windows()`
    /// and the identity-preserving reselection `set_windows` does (`Launcher::identity`).
    pub windows: Vec<Toplevel>,
    /// Script mode only: set once by `for_script`, never mutated afterward (no `set_lines` —
    /// the dmenu line list is fixed for the life of one open).
    pub lines: Vec<String>,
    /// Script mode, `--index`: Enter answers the line's position (`Reply::Index`), not its text.
    pub index: bool,
    /// Script mode, `--password`: no list, the query drawn as dots, wiped on drop (`Drop`).
    pub password: bool,
    /// Script mode, `--visible N`: an empty query lists the first N lines only.
    pub visible: Option<usize>,
    /// Script mode, `--columns`: a line reads `title<TAB>description` (`line_columns`).
    pub columns: bool,
    /// $PATH directories, in order, for the preview's "full path" of a command (the host sets
    /// them from the same `ScanEnv` the scan used); empty until then, or if never set — the
    /// preview falls back to naming $PATH alone.
    pub path_dirs: Vec<PathBuf>,
    /// A Nerd Font is configured: the `:` prefix lists the Nerd glyphs too (set at each open).
    pub nerd: bool,
    pub history: History,
    pub now: u64,
    pub results: Vec<Hit>,
    /// The calculator's answer for the query: None outside `Mode::All` and
    /// `Mode::Calc`, for a query that is no expression, or in All for one that does not look like
    /// math. Set by `rank`, with the row it makes.
    pub calc: Option<Calc>,
    /// The `timer` module is on (`offer_timer`): a `timer 15m tea` query gets its row.
    timer_offered: bool,
    /// What the query asks of the timer, with the row it makes (`rank`).
    pub(crate) timer: Option<TimerAsk>,
    /// The clipboard history's rows, a snapshot at open: empty unless the history
    /// is on. Changed through `set_clips` and the keys only; wiped when the box drops.
    pub clips: Vec<ClipRow>,
    /// The clipboard history as the Mod+Space open found it: `Ready` claims the `"` prefix in All,
    /// `Off` and `NoProtocol` make a bare `"` say why (`prefix::off_hint`); None in any other box.
    pub clipboard: Option<Clip>,
    /// User snippets read from `snippets.toml` at open: empty when absent or outside the app
    /// launcher; dropped when the box closes.
    pub snippets: Vec<Snippet>,
    /// The kill list's rows, in the order shown (`Mode::Processes` only; empty elsewhere).
    pub procs: Vec<ProcRow>,
    /// The kill list's question: the pid whose force kill was asked, until when it may be confirmed.
    proc_ask: Option<((i32, u64), Instant)>,
    /// The kill list: no row is selected, because the selected process went from the list. Enter
    /// does nothing until a key moves the selection (the neighbour that slid into its place was
    /// never chosen).
    proc_lost: bool,
    /// The kill list's signalled rows, with the last signal sent to each, until the next read.
    proc_marks: Vec<(i32, Sig)>,
    /// When the kill list last sent a signal: keys within `CONFIRM_AFTER` of it do nothing, so a
    /// double tap never signals twice.
    proc_signalled_at: Option<Instant>,
    /// How this open began (`for_apps`, `for_tools`, the others).
    pub origin: Origin,
    /// The Tools menu's state: the catalog, the level, the states read. None until `set_tools` or
    /// `for_tools`; dropped with the launcher.
    tools: Option<ToolsState>,
    /// The Tools mode's rows of the open level (the flat search's are the state's own).
    tool_level: Vec<ToolRow>,
    tool_level_hits: Vec<ToolHitRow>,
    /// The level and `ToolsState::rev` the level's rows were built at (None: not built).
    tool_level_key: Option<(Level, u64)>,
    /// How many times the level's rows were built (tests: a keystroke builds none).
    #[cfg(test)]
    tool_level_builds: u32,
    /// Whether `Source::Tool` hits index the flat search's rows (All, and a typed root query).
    tool_flat_shown: bool,
    /// The panel's search: the chips its last ranking matched, (entry, choice), picked by the
    /// next `refilter`; and per result the positions of the characters the query matched in the
    /// name. Empty otherwise.
    tool_chips: Vec<(usize, usize)>,
    tool_marks: Vec<Vec<u32>>,
    /// Per row of the visible page (`marks_top..`), the positions of the characters the query
    /// matched in its name: computed for the page alone, at rank time and when `top` moves.
    /// Dropped with the launcher.
    marks: Vec<Vec<u32>>,
    marks_top: usize,
    /// When the Clear row asked `Clear? ⏎`: it never expires (no timer), only another key or click cancels it.
    clear_asked: Option<Instant>,
    /// The instant of the key or click being handled: the host sets it before each one and the
    /// event uses it once (reset after it, so a stale instant never answers a later event).
    at: Option<Instant>,
    ranker: Ranker,
    /// The current mode was entered by typing its prefix: Backspace on the
    /// empty query goes back to All.
    by_prefix: bool,
    /// At the Tools panel's root, `/` or Space asked for the search: letters are text from then on,
    /// though the query is still empty. Backspace on the empty query gives them back.
    searching: bool,
    /// The character key that last acted at the panel's root (a letter, `/` or Space): its
    /// auto-repeats do nothing until a fresh press, wherever the press led (a level below, a
    /// prompt, the search).
    acted: Option<Key>,
    /// The row Enter on the Keybindings built-in was on: where `up` lands once `open_binds` opened
    /// the level.
    binds_from: Option<usize>,
    list_rows: usize,
    /// Whether the user has navigated the selection since the last query or mode change: an
    /// arrow key, PageUp/PageDown, Home/End or the wheel, and only on a non-empty list
    /// (`move_by`), or a switcher's Tab/Shift+Tab (`step`). Set back to false by every
    /// `refilter()` — a typed character, Backspace,
    /// Ctrl+U, Ctrl+W, Tab/BackTab (outside the switcher, where they step), a prefix jump (2026-10-05): the selection is on top
    /// unless the user navigated since the last query or mode change. Until then, a catalog
    /// or window update puts the selection back on top instead of carrying it along by
    /// identity: the catalog arrives after the first window has been auto-selected, and a
    /// hasty Enter must not land on that window once apps outrank it. Once `moved` is set,
    /// `identity` keeps tracking the user's choice, until the next refilter.
    moved: bool,
    /// The window switcher (launcher 2): `for_windows` only. Tab steps instead of switching mode.
    switcher: bool,
}

impl Launcher {
    fn new(config: LauncherConfig, mode: Mode) -> Launcher {
        let list_rows = usize::from(config.rows).max(1);
        Launcher {
            config,
            mode,
            query: String::new(),
            selected: 0,
            card_pick: None,
            top: 0,
            message: None,
            prompt: None,
            catalog: None,
            entries: None,
            recent: None,
            preview: None,
            action_list: None,
            queries_path: None,
            recall: None,
            home: None,
            windows: Vec::new(),
            lines: Vec::new(),
            index: false,
            password: false,
            visible: None,
            columns: false,
            path_dirs: Vec::new(),
            nerd: false,
            history: History::empty(0),
            now: 0,
            results: Vec::new(),
            calc: None,
            timer_offered: false,
            timer: None,
            clips: Vec::new(),
            clipboard: None,
            snippets: Vec::new(),
            procs: Vec::new(),
            proc_ask: None,
            proc_lost: false,
            proc_marks: Vec::new(),
            proc_signalled_at: None,
            origin: Origin::Other,
            tools: None,
            tool_level: Vec::new(),
            tool_level_hits: Vec::new(),
            tool_level_key: None,
            #[cfg(test)]
            tool_level_builds: 0,
            tool_flat_shown: true,
            tool_chips: Vec::new(),
            tool_marks: Vec::new(),
            marks: Vec::new(),
            marks_top: 0,
            clear_asked: None,
            at: None,
            ranker: Ranker::new(),
            by_prefix: false,
            searching: false,
            acted: None,
            binds_from: None,
            list_rows,
            moved: false,
            switcher: false,
        }
    }

    /// What makes a result the "same" one across a refilter, independent of its numeric index:
    /// a window by its `Toplevel::selector` (a window's index shifts whenever another window
    /// opens or closes before it in the list), an app by its `DesktopEntry::id`, a command by
    /// its name; a dmenu line has no identity beyond its position (the list never changes while
    /// the launcher is open), so it keeps the old rule. Read from `self.windows`/`self.catalog`
    /// as they are *now*: called both before and after `set_windows`/`set_catalog` replace them.
    fn identity(&self, source: Source) -> Option<Identity> {
        Some(match source {
            Source::Window(i) => Identity::Window(self.windows.get(i)?.selector.clone()),
            Source::App(i) => Identity::App(self.catalog.as_ref()?.apps.get(i)?.id.clone()),
            Source::Command(i) => Identity::Command(self.catalog.as_ref()?.commands.get(i)?.clone()),
            Source::Line(i) => Identity::Line(i),
            Source::Calc => Identity::Calc,
            Source::Timer => Identity::Timer,
            Source::Search => Identity::Search,
            Source::Symbol(row) => Identity::Symbol(row.set, row.en),
            Source::Shell => Identity::Shell,
            Source::Clip(i) => Identity::Clip(self.clips.get(i)?.id),
            Source::ClipClear => return None,
            Source::Proc(i) => {
                let row = self.procs.get(i)?;
                Identity::Proc(row.pid, row.start)
            }
            Source::Tool(i) => Identity::Tool(self.tool_rows().get(i)?.id),
            Source::File(i) => Identity::File(self.recent.as_ref()?.get(i)?.path.clone()),
            Source::Snippet(i) => Identity::Snippet(i),
            Source::Entry(i) => {
                let e = self.entries.as_ref()?;
                let item = e.items.get(i)?;
                Identity::Entry(source_key(&e.sources.get(item.source)?.name, &item.line))
            }
        })
    }
}

/// The history rows' text is overwritten before it is freed, previews included (docs/decisions.md, "The clipboard history
/// is off by default, kept in memory, and wiped when removed").
fn wipe_clips(clips: &mut [ClipRow]) {
    for c in clips {
        wipe(&mut c.preview);
        wipe(&mut c.first);
    }
}

/// `--password`: the typed text is overwritten before it is freed (where practical: the copies
/// SCTK and xkbcommon made of each key are out of reach).
impl Drop for Launcher {
    fn drop(&mut self) {
        if self.password {
            wipe(&mut self.query);
        }
        wipe_clips(&mut self.clips);
    }
}

#[cfg(test)]
mod tests;
