//! `Done`, what an activation leaves for the glue to do once it has run.

use crate::files::show::ShowItems;
use alpheus_common::exec::argv::Argv;
use alpheus_ipc::launcher_ipc::reply::Reply;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Close,
    /// Script mode: send this (Reply::Chosen, or Reply::Index under `--index`) to the waiting
    /// client, then close.
    Reply(Reply),
    /// A built-in of the Tools menu (an index into `BUILTINS`): the box closes, then the glue
    /// replays its verb.
    Builtin(usize),
    /// A built-in with fixed choices, and the label chosen: replayed the same way.
    BuiltinChoice(usize, String),
    /// A symbol to type with `argv` (the open's `type`), once the box has closed (`type_text`).
    Type {
        argv: Argv,
        text: String,
        /// The history id, kept once the typing command started (`type_recorded`).
        record: String,
    },
    /// A named countdown: the box closes, then the glue starts the timer.
    Timer {
        secs: u32,
        label: String,
    },
    /// Open folder: the box closes, then the glue starts the `gdbus` call (`show::start`).
    ShowFolder(ShowItems),
}
