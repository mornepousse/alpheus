//! `PowerEntry`, what a row of the power menu runs.

use alpheus_bar::launch::session::Session;
use alpheus_common::exec::argv::Argv;
use alpheus_config::bar::bar_config::BarConfig;
use std::borrow::Cow;

/// What a row runs: a fixed session entry (its `[quick]` command) or a user row (its
/// `[[power.entry]]`, by index).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEntry {
    Session(Session),
    /// The index into `PowerConfig::entry`.
    User(usize),
}

impl PowerEntry {
    /// Its command: the `[quick]` one for a fixed row, the `run` of its `[[power.entry]]` for a
    /// user row (None past the entries, so nothing runs).
    pub fn command(self, c: &BarConfig) -> Option<&Argv> {
        match self {
            PowerEntry::Session(s) => s.command(&c.quick),
            PowerEntry::User(i) => c.power.entry.get(i).map(|e| &e.run),
        }
    }

    /// In the log: "power off" for a fixed row, "entry 2" (its position, from 1) for a user row,
    /// whose name may name the user.
    pub fn word(self) -> Cow<'static, str> {
        match self {
            PowerEntry::Session(s) => Cow::Borrowed(s.word()),
            PowerEntry::User(i) => Cow::Owned(format!("entry {}", i + 1)),
        }
    }

    /// In the "power menu shown" line: a fixed row by its `[quick]` key, a user row as "entry N".
    pub(super) fn setting(self) -> Cow<'static, str> {
        match self {
            PowerEntry::Session(s) => Cow::Borrowed(s.setting()),
            PowerEntry::User(_) => self.word(),
        }
    }
}
