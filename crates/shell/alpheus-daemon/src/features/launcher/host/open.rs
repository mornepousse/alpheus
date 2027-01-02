//! What an app launcher's open reads before it shows: the model's own inputs and the history file.

use crate::features::launcher::surface::opening::history_path_for;
use alpheus_base::log::write as log;
use alpheus_common::paths;
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::bar::bar_config::FontConfig;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher_kit::symbols;
use alpheus_launcher_kit::usage::history::History;

/// The model of an apps open: the app launcher, with the Nerd glyphs on when the bar's font is a
/// Nerd Font (read at each open), and the timer row with the `timer` module on.
pub(super) fn apps_open_model(
    config: LauncherConfig,
    windows: Vec<Toplevel>,
    (history, now): (History, u64),
    font: &FontConfig,
    timer: bool,
) -> Launcher {
    let mut model = Launcher::for_apps(config, windows, history, now);
    // `timer 15m tea` only with the `timer` module on.
    model.offer_timer(timer);
    model.nerd = symbols::lookup::nerd_on(font);
    model.home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'));
    model
}

/// The history file of `config` (empty with the history off or no state dir), its warning logged.
pub(crate) fn load_history(config: &LauncherConfig, now: u64) -> History {
    match history_path_for(config, &paths::state_dir()) {
        Some(path) => {
            let (h, warning) = History::load(&path, config.history, now);
            if let Some(w) = warning {
                log(&w);
            }
            h
        }
        None => History::empty(0),
    }
}
