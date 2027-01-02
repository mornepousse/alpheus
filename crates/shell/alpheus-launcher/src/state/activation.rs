//! `Activation`, what Enter, Ctrl+Enter or a click asks the run to do.

use crate::state::clip_act::ClipAct;
use crate::state::file_action::FileAction;
use crate::tools::nav::tool_action::ToolAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activation {
    /// action: index into DesktopEntry.actions (None: the main Exec).
    App {
        index: usize,
        action: Option<usize>,
    },
    /// An app's main Exec held open in the configured terminal (`terminal_hold`).
    AppTerminal {
        index: usize,
    },
    Window(usize),
    /// A $PATH command, by itself (never through `sh -c`); terminal: held open in the
    /// configured terminal (Enter, `terminal_hold`); false: detached, no terminal (Ctrl+Enter).
    Command {
        index: usize,
        terminal: bool,
    },
    /// Typed text run through `sh -c` (Commands mode only); terminal: held open in the
    /// configured terminal (Enter, `terminal_hold`); false: detached, no terminal (Ctrl+Enter).
    Shell {
        text: String,
        terminal: bool,
    },
    /// Script mode: the chosen line and its position in the client's order (`--index`), or the
    /// typed text when nothing matched (line None).
    Choose {
        text: String,
        line: Option<usize>,
    },
    /// A command-source entry: its source's `run` with the whole line.
    Entry(usize),
    /// The text for the clipboard: handed to `Config::copy` on its stdin, never on an argv. A
    /// picked symbol also carries its history id (`symbol_key`); the calculator's answer none.
    Copy {
        text: String,
        record: Option<String>,
    },
    /// Shift+Enter on a symbol row with `Config::type_argv` set: the symbol goes on that program's
    /// stdin once the box has closed, and `record` is its history id (as for `Copy`).
    Type {
        text: String,
        record: String,
    },
    /// The `?` row: `Config::open` with this URL appended, in a scope like an app; never recorded.
    Open {
        url: String,
    },
    /// A clipboard history row's Enter: the history's entry (by id, never its text) goes back to
    /// the selection. Never performed by `run::perform`: the app handles it first.
    Clip {
        id: u64,
    },
    /// A clipboard history row's `Send to Notes` (`Ctrl+K`): appends the history
    /// entry (by id, never its text) to the active notepad tab. Handled by the daemon.
    ClipToNotes {
        id: u64,
    },
    /// A clipboard history row's own action on the entry's whole text (`Ctrl+K`): by id, like the
    /// two above, and handled by the daemon.
    ClipRun {
        id: u64,
        act: ClipAct,
    },
    /// The timer row's Enter: a countdown of `secs`, named `label` (empty: unnamed).
    Timer {
        secs: u32,
        label: String,
    },
    /// A Tools menu row: what the glue runs after the box closed.
    Tool(ToolAction),
    /// A recent file's row (`index` into `Launcher::recent`): never recorded in the history.
    File {
        index: usize,
        action: FileAction,
    },
}
