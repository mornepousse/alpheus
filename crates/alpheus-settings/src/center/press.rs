//! The step a press takes, from what is seen: which window is ours, and what to do with it.

use crate::center::{seen::Seen, step::Step};
use alpheus_common::config::terminals::window::APP_ID;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_compositor::state::{compositor_state::CompositorState, toplevel::Toplevel};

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
