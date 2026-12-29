//! `Entry`, one tool of the catalog.

use crate::tools::catalog::blocked::Blocked;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::entry_kind::EntryKind;
use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: EntryKind,
    pub name: String,
    /// An index into `Catalog::categories`; `None`: the root.
    pub category: Option<usize>,
    pub icon: Option<char>,
    /// A root user entry sorts among the categories by it (default 50); a built-in's is unused.
    pub order: u16,
    pub choices: Choices,
    pub confirm: bool,
    /// The label of the typed text the entry asks for, after its choice if it has one.
    pub ask: Option<String>,
    /// Fixed choices that ask differently: another label, or `None` for no prompt at all (the scan's
    /// sweep has no target, "Specific ports" asks for ports too). Empty for a user entry.
    pub ask_overrides: Vec<(String, Option<String>)>,
    /// Whether a state is known for it: a built-in with a daemon-side state, a user entry with `state`.
    pub has_state: bool,
    /// The history key; a fixed choice appends `/<choice>` (`Catalog::choice_key`).
    pub key: String,
    /// The letter that runs it from the Tools menu's root: `None` when it wants none or lost it to an earlier claimant.
    pub letter: Option<char>,
    /// One line on what it does: a built-in's table text (borrowed, never copied), a user entry's
    /// `description`, or none.
    pub description: Option<Cow<'static, str>>,
    /// Why a built-in shows dim (its description is then the reason); None for a row that runs.
    pub blocked: Option<Blocked>,
}

impl Entry {
    /// The prompt label for `choice` (None for an entry with no choices): none when it asks nothing.
    pub fn ask_for(&self, choice: Option<&str>) -> Option<&str> {
        if let Some(c) = choice
            && let Some((_, label)) = self.ask_overrides.iter().find(|(k, _)| k == c)
        {
            return label.as_deref();
        }
        self.ask.as_deref()
    }
}
