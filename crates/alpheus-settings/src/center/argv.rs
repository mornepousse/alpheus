//! The command line of the managed window's terminal.

use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;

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
