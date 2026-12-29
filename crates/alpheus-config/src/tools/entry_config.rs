//! `EntryConfig`, one `[[tools.entry]]` table, and how its letters are read.

use alpheus_common::exec::argv::{Argv, optional};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// One `[[tools.entry]]` table: every key but `run` may be left out.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryConfig {
    #[serde(default)]
    pub name: String,
    /// A `[[tools.category]]` or a built-in category; absent: the root.
    pub category: Option<String>,
    pub icon: Option<String>,
    pub order: Option<u16>,
    /// Argv, no shell; with choices, one element is exactly `{choice}`.
    pub run: Argv,
    /// `terminal` in front of `run`.
    #[serde(default)]
    pub terminal: bool,
    /// `terminal_hold` in front of `run`.
    #[serde(default)]
    pub hold: bool,
    #[serde(default)]
    pub confirm: bool,
    /// Argv run when the Tools mode is entered: exit 0 is on, any other exit off.
    #[serde(default, deserialize_with = "optional")]
    pub state: Option<Argv>,
    #[serde(default)]
    pub choices: Vec<String>,
    /// Argv whose output lines are the choices, run at drill-in.
    #[serde(default, deserialize_with = "optional")]
    pub choices_cmd: Option<Argv>,
    /// A label: the entry asks for a text (after its choice, if any) and `run` holds `{text}`.
    pub ask: Option<String>,
    /// The letter that runs the entry from the Tools panel: one lowercase ASCII letter.
    #[serde(default, deserialize_with = "letter")]
    pub key: Option<char>,
    /// One line on what the entry does, shown under its name; absent: its category's name.
    pub description: Option<String>,
    /// 1-based position in the file (what logs name an entry by); set after parsing.
    #[serde(skip)]
    pub position: usize,
}

impl EntryConfig {
    /// Whether the entry has choices, fixed or dynamic.
    pub fn has_choices(&self) -> bool {
        !self.choices.is_empty() || self.choices_cmd.is_some()
    }
}

/// One character of `a` to `z`.
fn letter_of<E: serde::de::Error>(s: &str) -> Result<char, E> {
    let mut cs = s.chars();
    match (cs.next(), cs.next()) {
        (Some(c @ 'a'..='z'), None) => Ok(c),
        _ => Err(E::custom("expected one lowercase letter, a to z")),
    }
}

fn letter<'de, D: Deserializer<'de>>(d: D) -> Result<Option<char>, D::Error> {
    Option::<String>::deserialize(d)?.map(|s| letter_of(&s)).transpose()
}

pub(crate) fn letter_map<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, char>, D::Error> {
    BTreeMap::<String, String>::deserialize(d)?.into_iter().map(|(id, s)| Ok((id, letter_of(&s)?))).collect()
}
