//! `KeepAwake`, a `[quick]` toggle: the command that flips it and where its state is read.

use alpheus_common::exec::argv::Argv;

/// `[quick] keep_awake = { toggle, state }`: the command that flips Keep awake, run as given and
/// never through a shell, and where its state is read from (`toggle_state`'s forms; "" is unknown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepAwake {
    pub toggle: Argv,
    pub state: String,
}
