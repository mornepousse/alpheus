//! `Outcome`, what a key or a click leaves for the glue to apply.

use crate::state::activation::Activation;
use crate::state::clip_edit::ClipEdit;
use crate::tools::nav::job::Job;
use alpheus_launcher_kit::processes::sig::Sig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Redraw,
    Close,
    Activate(Activation),
    /// The history changed (pin, delete, clear): the box stays open.
    Edit(ClipEdit),
    /// The Tools mode was entered by the `/` prefix: the host reads the built-ins' states and the
    /// reader reads the entries' (the job, when any has a `state`). A drill or a confirm from a
    /// Mod+Space hit reads none (the rows show no switch there).
    EnterTools(Option<Job>),
    /// A `choices_cmd` level was opened: the reader reads its lines.
    ReadChoices(Job),
    /// Backspace at the Tools root of a Mod+Space open: the model is back in All.
    BackToAll,
    /// A confirmation question was asked: the host syncs its timer.
    Asked,
    /// Enter on the Keybindings built-in: the host reads the compositor's bindings and hands them
    /// to `open_binds`.
    OpenBinds,
    /// Ctrl+R with the query history on: the host reads the file and hands the rows to `open_recall`.
    Recall,
    /// Delete in the sheet of recent searches: the host drops the query from the file.
    ForgetQuery(String),
    /// The kill list's Enter (`Sig::Term`) or its confirmed Ctrl+Enter (`Sig::Kill`): the glue
    /// sends the signal if the pid still started at `start`, then reports back (`signal_result`).
    Signal {
        pid: i32,
        start: u64,
        sig: Sig,
    },
}
