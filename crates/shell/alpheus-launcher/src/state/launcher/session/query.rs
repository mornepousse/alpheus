//! The query and the mode: switching the mode, the prefix of the query, a changed query.

use crate::state::launcher::*;

impl Launcher {
    pub(in crate::state::launcher) fn switch_mode(&mut self, m: Mode) -> Outcome {
        if self.is_bare() || self.switcher {
            return Outcome::Nothing;
        }
        if m == self.mode {
            // The tab already shown: the sheet over it still closes.
            return if self.recall.take().is_some() { Outcome::Redraw } else { Outcome::Nothing };
        }
        if self.mode == Mode::Tools {
            self.forget_tools();
        }
        self.mode = m;
        self.by_prefix = false;
        self.recall = None;
        self.query_changed()
    }

    /// The query's prefix (`?`, `:`, `$`, `"`, `;`) and its text: only in All (`--password` is a
    /// dmenu, so Script: the secret is never parsed). A configured mode prefix is taken before, by
    /// `take_prefix`.
    pub fn prefixed(&self) -> Option<(Prefix, &str)> {
        split_query(self.mode, &self.query, &self.config, self.clipboard_claimed(), self.snippets_claimed())
    }

    pub(in crate::state::launcher) fn query_changed(&mut self) -> Outcome {
        self.message = None;
        self.refilter();
        Outcome::Redraw
    }
}

/// `Launcher::prefixed`'s rule on loose fields.
pub(in crate::state::launcher) fn split_query<'a>(
    mode: Mode,
    query: &'a str,
    config: &LauncherConfig,
    clipboard: bool,
    snippets: bool,
) -> Option<(Prefix, &'a str)> {
    if mode != Mode::All {
        return None;
    }
    prefix::split(query, config.search_enabled(), clipboard, snippets)
}
