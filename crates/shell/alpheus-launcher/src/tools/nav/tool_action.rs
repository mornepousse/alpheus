//! `ToolAction`, what the glue does for a step.

/// What a row runs. `Builtin` indexes `catalog::builtin::table::BUILTINS`; `User` names the catalog entry (its
/// `EntryKind::User` indexes the `[[tools.entry]]` list), the chosen line and the typed text, whole.
/// The text is never written to a log or to the history.
#[derive(Clone, PartialEq, Eq)]
pub enum ToolAction {
    /// A built-in (an index into `BUILTINS`), with its fixed choice and typed text when it has them.
    Builtin {
        index: usize,
        choice: Option<String>,
        text: Option<String>,
    },
    User {
        entry: usize,
        choice: Option<String>,
        text: Option<String>,
    },
}

// By hand: the typed text never reaches a `{:?}`, a panic message or an assertion's output.
impl std::fmt::Debug for ToolAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolAction::Builtin { index, choice, text } => {
                write!(f, "Builtin {{ index: {index}, choice: {choice:?}, text: {} }}", if text.is_some() { "Some(..)" } else { "None" })
            }
            ToolAction::User { entry, choice, text } => {
                write!(f, "User {{ entry: {entry}, choice: {choice:?}, text: {} }}", if text.is_some() { "Some(..)" } else { "None" })
            }
        }
    }
}
