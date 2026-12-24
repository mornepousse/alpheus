//! The request the daemon is sent for the options: the tab, then the preset or the tool.

use alpheus_center::app::center::run::options::Options;
use alpheus_center::state::tab::Tab;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;

/// The request for the options: the tab when it was given, then the preset or the tool. The wire
/// has no `then` without a tab, so a tool brings its own and a preset the Diagnostics one.
/// `--managed` is the daemon's own token and is never asked for.
pub fn ask_of(o: &Options, tab_given: bool) -> CenterAsk {
    let (tab, then) = match (o.preset, o.tool) {
        (Some(p), _) => (Some(Tab::Diagnostics), Some(CenterThen::Preset(p.slug().to_string()))),
        (None, Some(t)) => (Some(t.tab()), Some(CenterThen::Tool(t.slug().to_string()))),
        (None, None) => (tab_given.then_some(o.tab), None),
    };
    // The page rides on the tab's name (`settings/notifications`): the wire has no field for it.
    let tab = tab.map(|t| match (t, o.page) {
        (Tab::Settings, Some(p)) => format!("{}/{}", t.slug(), p.slug()),
        _ => t.slug().to_string(),
    });
    CenterAsk { tab, then }
}
