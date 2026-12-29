//! `alpheus-launch --popup <module>`: a bar module's left click from a key. The module's cell on
//! the focused output's bar is found, then the click's own rule applies (`wayland/app/mod.rs` `click`): the
//! user's left binding first, else the module's popup, else its tab. A module not on that bar is
//! refused, never opened anchored nowhere.
//!
//! See: docs/features/bar.md, docs/cli.md.

use super::*;
use alpheus_bar::input::actions::bound::Bound;
use alpheus_bar::input::actions::{self, ClickAction};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use std::time::{Duration, Instant};

/// A second `--popup` this soon after the first one opened its popup is a re-fired key press.
pub(super) const POPUP_DEBOUNCE: Duration = Duration::from_millis(250);

/// Whether a `--popup` for `wanted` at `now` is the re-fired press that opened `shown` (a popup
/// and when a verb opened it, if one did).
pub(super) fn debounced(shown: Option<(ModulePopup, Option<Instant>)>, wanted: ModulePopup, now: Instant) -> bool {
    matches!(shown, Some((p, Some(at))) if p == wanted && now.saturating_duration_since(at) < POPUP_DEBOUNCE)
}

/// The popup of a `--popup` word. Done, also when the click opens nothing; an error when the
/// module is not on the focused output's bar.
pub(crate) fn popup_verb(app: &mut App, qh: &QueueHandle<App>, verb: PopupVerb) -> Reply {
    let Some(bar) = app.verb_bar() else { return Reply::Error(format!("the {} module is not on the bar", verb.word())) };
    let resolved = resolve(&app.bar, &bar.name, bar.last.as_ref(), verb);
    let (click, anchor, target) = match resolved {
        Ok(r) => r,
        Err(e) => return Reply::Error(e),
    };
    let wanted = match &click {
        Click::Popup(p) | Click::Bound(Bound::Popup(p)) => Some(*p),
        _ => None,
    };
    let shown = app.popup.shown_by_verb();
    if wanted.is_some_and(|p| debounced(shown, p, Instant::now())) {
        return Reply::Done;
    }
    log(&format!("popup: verb {}", verb.word()));
    match click {
        Click::Popup(p) | Click::Bound(Bound::Popup(p)) => {
            // No press to grab with: the popup takes the keyboard without a grab (`popup_open`).
            let press = app.last_press.take();
            app.module_toggle(p, anchor, &target);
            app.last_press = press;
        }
        Click::Bound(Bound::Nothing) => {}
        Click::Bound(Bound::Run(argv)) => {
            let serving = app.notifications().is_some_and(|n| n.held());
            let out = app.config_errors.clicked(app.exec.as_ref(), actions::click::target_module(&target), Button::Left, &argv, serving);
            app.map_config_errors(out);
        }
        Click::Bound(Bound::Center(ask)) => app.run_action(Some(ClickAction::Center(ask))),
        Click::Bound(Bound::Launcher) => app.launcher_toggle(qh),
        Click::Bound(Bound::Dnd) => {
            let out = app.dnd.set(!app.dnd.on());
            app.map_dnd(out);
        }
        Click::Action(action) => app.run_action(action),
    }
    Reply::Done
}

mod click;
#[cfg(test)]
mod tests;

use click::{Click, resolve};
