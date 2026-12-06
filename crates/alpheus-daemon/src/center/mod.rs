//! The managed control-center window, decided: what a press of any door does, from what the
//! daemon sees. This is the pure half (`press`, `managed_argv`); the other halves start, watch and
//! signal the terminal.
//!
//! Which window is ours: while our child runs, the toplevel whose app id is `alpheus`; with our
//! child gone, none is. Without a window list each press opens a new window, once the last one
//! is older than `GRACE`.
//!
//! A child started less than `GRACE` ago whose window is not yet listed is a window being mapped:
//! a press then opens nothing (a second terminal would retire the first one).
//!
//! Never:
//! - read the clock, a file or the compositor: the caller passes what it saw;
//! - name a window that is not ours: the child's end is the only proof a window is ours.
//!
//! See: docs/features/control-center.md ("The managed window (the daemon's half)").

mod app;
mod run;

pub(crate) use run::{Center, Setup};

use crate::compositor::{CompositorState, Toplevel};
use alpheus_common::config::terminals::APP_ID;
use alpheus_common::launcher_ipc::{CenterAsk, CenterThen};
use std::time::Duration;

/// How long a terminal just started is given to map its window: a press in that time that finds
/// no window of ours waits for it instead of starting a second terminal (a terminal takes about
/// 150 ms to show; sway's key repeat comes faster still).
pub(crate) const GRACE: Duration = Duration::from_secs(1);

/// What a press looks at: our child, the compositor's windows, the window's busy lock.
pub struct Seen<'a> {
    /// The terminal the daemon started still runs.
    pub ours_alive: bool,
    /// Our terminal's process id, when it is running and the executor gives one.
    pub ours_pid: Option<u32>,
    /// The compositor's windows; None until it answered or when it gives none.
    pub compositor: Option<&'a CompositorState>,
    /// A tool runs inside the window (its busy lock is held).
    pub busy: bool,
    /// Our terminal was started less than `GRACE` ago: its window may not be mapped yet.
    pub young: bool,
}

/// What a press does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Start a new terminal.
    Start,
    /// Bring our window to the front.
    Focus { selector: String },
    /// Bring it to the front and send it the tab (or tool) asked.
    FocusAndShow { selector: String },
    /// Send the tab (or tool) asked to the window still opening, without focusing: it is not
    /// listed yet.
    Show,
    /// End our terminal.
    Close,
    /// Nothing: a tool is running in the focused window.
    Nothing,
    /// Nothing: our terminal was just started and its window is not listed yet.
    Wait,
}

/// Our window: of the app id, and, when any of them names a process, the one whose pid is our
/// terminal's (a window left by a daemon that restarted is not ours, nor is one the user opened).
/// A compositor that names no pid for them: the focused one of the app id, else the last listed.
fn ours(c: &CompositorState, pid: Option<u32>) -> Option<&Toplevel> {
    let known = c.toplevels.iter().any(|t| t.class == APP_ID && t.pid.is_some());
    let mut found = c.toplevels.iter().filter(|t| t.class == APP_ID && (!known || (t.pid.is_some() && t.pid == pid)));
    let first = found.next()?;
    Some(found.fold(first, |best, t| if t.focused || !best.focused { t } else { best }))
}

/// The step a press takes. `ask` names a tab when a door wants one, none for the plain toggle.
pub fn press(ask: &CenterAsk, seen: &Seen) -> Step {
    if !seen.ours_alive {
        return Step::Start;
    }
    let Some(window) = seen.compositor.and_then(|c| ours(c, seen.ours_pid)) else {
        return match (seen.young, ask.tab.is_some()) {
            (false, _) => Step::Start,
            (true, true) => Step::Show,
            (true, false) => Step::Wait,
        };
    };
    let selector = window.selector.clone();
    match (ask.tab.is_some(), window.focused, seen.busy) {
        (true, ..) => Step::FocusAndShow { selector },
        (false, false, _) => Step::Focus { selector },
        (false, true, false) => Step::Close,
        (false, true, true) => Step::Nothing,
    }
}

/// The command the terminal runs: `alpheus --managed TOKEN`, then the tab and the preset or tool.
pub fn managed_argv(ask: &CenterAsk, token: &str) -> Vec<String> {
    let mut argv: Vec<String> = ["alpheus", "--managed", token].map(String::from).into();
    if let Some(tab) = &ask.tab {
        argv.extend(["--tab".to_string(), tab.clone()]);
    }
    match &ask.then {
        Some(CenterThen::Preset(p)) => argv.extend(["--preset".to_string(), p.clone()]),
        Some(CenterThen::Tool(t)) => argv.extend(["--tool".to_string(), t.clone()]),
        None => {}
    }
    argv
}

#[cfg(test)]
mod tests;
