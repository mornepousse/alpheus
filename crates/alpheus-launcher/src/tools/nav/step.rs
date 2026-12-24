//! `Step`, what a key did in the menu.

use crate::tools::nav::job::Job;
use crate::tools::nav::tool_action::ToolAction;

/// What `ToolsState::enter` decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A level was opened; a `choices_cmd` entry carries the read to start.
    Drill(Option<Job>),
    /// The question shows (or shows again).
    Ask,
    /// Too soon after the question: nothing.
    Wait,
    Run(ToolAction),
    /// The Keybindings built-in: the glue reads the bindings, then `open_binds` opens the level,
    /// `up` landing on the given row (from the root's flat search, the entry in its category).
    Binds(usize),
    /// A dim row with no place to turn it on: its reason, for the help line.
    Say(String),
}
