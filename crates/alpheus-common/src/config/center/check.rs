//! `Check`, a health check declared in `config.toml`.

use crate::exec::argv::Argv;
use serde::Deserialize;

/// A check the user declared: `run` a command, exit 0 is fine; `fix` is shown, never run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// 1 to 40 characters, no control character.
    pub name: String,
    pub run: Argv,
    /// At most 200 characters.
    pub fix: Option<String>,
}

/// A check as the file writes it, its `run` not yet checked: a bad one drops alone, with a
/// warning, where an `Argv` read with the file would refuse the whole of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawCheck {
    name: String,
    run: Vec<String>,
    fix: Option<String>,
}

impl RawCheck {
    /// The check this declares; None for a name out of bounds, a `run` that is no command, or a
    /// `fix` too long to show.
    pub(super) fn checked(self) -> Option<Check> {
        let plain = |t: &str| !t.chars().any(|ch| ch.is_control() || crate::text::invisible(ch));
        let name = (1..=40).contains(&self.name.chars().count()) && plain(&self.name);
        let fix = self.fix.as_ref().is_none_or(|f| f.chars().count() <= 200 && plain(f));
        // Read as words and checked here, so that a bad `run` drops this check and not the file.
        let run = Argv::new(self.run).ok()?;
        (name && fix).then_some(Check { name: self.name, run, fix: self.fix })
    }
}
