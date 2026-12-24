//! `Builtin`, a tool the menu ships with.

pub mod builtin_action;
pub mod states;
pub mod table;

use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::table::BUILTINS;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;

#[derive(Debug, Clone, Copy)]
pub struct Builtin {
    pub id: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    /// What it does, in one plain line from the user's side: at most 40 characters, no trailing
    /// period (the command panel's second line and detail card).
    pub description: &'static str,
    pub glyph: char,
    pub action: BuiltinAction,
    /// The default letter that runs it from the Tools menu's root (`[tools] keys` overrides it).
    pub key: Option<char>,
    /// Words the flat search matches that are never drawn ("shutdown" for Schedule power off).
    pub words: &'static str,
}

impl Builtin {
    /// The table row `self` with hidden search words.
    const fn with_words(self, words: &'static str) -> Builtin {
        Builtin { words, ..self }
    }

    /// The table row `self` with a default letter.
    const fn with_key(self, key: char) -> Builtin {
        Builtin { key: Some(key), ..self }
    }

    /// The control center tab a `Tab` built-in opens: its id after `tab.` (`tab.displays` is
    /// `displays`). Derived, not written twice, so the diagnostics tab's name is
    /// written only by the glue's `join.rs`.
    pub fn tab_slug(&self) -> Option<&'static str> {
        match self.action {
            BuiltinAction::Tab => self.id.strip_prefix("tab."),
            _ => None,
        }
    }

    /// What the managed window is asked when this built-in is chosen with `[actions] open_tab` empty:
    /// a `Tab` its own tab, a `Preset` the Diagnostics tab and its preset. None for any other.
    pub fn center_ask(&self) -> Option<CenterAsk> {
        match self.action {
            BuiltinAction::Preset(p) => {
                let tab = BUILTINS.iter().find(|b| b.id == "tab.diagnostics")?.tab_slug()?;
                Some(CenterAsk { tab: Some(tab.into()), then: Some(CenterThen::Preset(p.slug().into())) })
            }
            _ => Some(CenterAsk { tab: Some(self.tab_slug()?.into()), then: None }),
        }
    }
}

const fn b(
    id: &'static str,
    label: &'static str,
    category: &'static str,
    description: &'static str,
    glyph: char,
    action: BuiltinAction,
) -> Builtin {
    Builtin { id, label, category, description, glyph, action, key: None, words: "" }
}
