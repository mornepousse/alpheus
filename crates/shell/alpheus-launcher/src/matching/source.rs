//! `Source`, what a hit names: an index into one of the lists, or a row that stands alone.

use alpheus_launcher_kit::symbols::row::Row;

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
    /// The row that starts a named countdown (`Launcher::timer` holds it): first in All.
    Timer,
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
    /// A user snippet (`;`): an index into the model's `snippets`.
    Snippet(usize),
}
