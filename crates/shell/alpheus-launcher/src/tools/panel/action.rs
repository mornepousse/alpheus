//! `Action`, what a tool's card offers.

use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::table::BUILTINS;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::entry::Entry;
use crate::tools::catalog::entry_kind::EntryKind;

/// A line of a tool's detail card, derived from what the tool is (never written per tool).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action<'a> {
    /// `Run ⏎`.
    Run,
    /// `Open ⏎`: it opens a panel or a box of its own.
    Open,
    /// `Choose →`: it has choices.
    Choose,
    /// `Type <label> ⏎`: it asks for a text, under this label.
    Type(&'a str),
    /// `Confirm ⏎ ⏎`: it asks first.
    Confirm,
    /// `Turn on/off ⏎`: a state it flips.
    Toggle,
    /// `Quick key <letter>`.
    QuickKey(char),
}

/// Whether a built-in's action opens something rather than doing it at once.
fn opens(action: BuiltinAction) -> bool {
    matches!(
        action,
        BuiltinAction::Quick(_)
            | BuiltinAction::Tab
            | BuiltinAction::Preset(_)
            | BuiltinAction::Notes
            | BuiltinAction::Timer
            | BuiltinAction::Clipboard
            | BuiltinAction::Emoji
            | BuiltinAction::Power
            | BuiltinAction::Kill
            | BuiltinAction::Binds
            | BuiltinAction::Popup(_)
    )
}

/// The detail card's actions for `entry`: what Enter does first (choose, type, flip, confirm,
/// open or run), what follows it (a prompt after a choice, a question after any of them: a toggle
/// that asks lists the flip, then the question), then its letter. A dim row: `Open` or nothing.
pub fn actions(entry: &Entry) -> Vec<Action<'_>> {
    // A dim row: Enter opens the place that turns it on, or only says why.
    if let Some(why) = &entry.blocked {
        return if why.tab().is_some() { vec![Action::Open] } else { Vec::new() };
    }
    let choices = !matches!(entry.choices, Choices::None);
    let mut out = Vec::new();
    if choices {
        out.push(Action::Choose);
    }
    if let Some(label) = &entry.ask {
        out.push(Action::Type(label));
    }
    // A plain tool that asks: the question is what Enter does, no `Run` above it.
    if out.is_empty() && (entry.has_state || !entry.confirm) {
        let builtin = match entry.kind {
            EntryKind::Builtin(b) => BUILTINS.get(b).map(|b| b.action),
            EntryKind::User(_) => None,
        };
        out.push(if entry.has_state {
            Action::Toggle
        } else if builtin.is_some_and(opens) {
            Action::Open
        } else {
            Action::Run
        });
    }
    if entry.confirm {
        out.push(Action::Confirm);
    }
    out.extend(entry.letter.map(Action::QuickKey));
    out
}
