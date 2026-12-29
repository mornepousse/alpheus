//! The tab a click on one of the shell's own notices opens.

use crate::notify::{activation::activation, center::Center};
use alpheus_bar::input::actions::{Action, checked};
use alpheus_common::exec::argv::Argv;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_vocab::notify::incoming::{BATTERY_TAG, FAILED_TAG};

/// Each tag and the tab its notice opens.
const TAB_OF_TAG: [(&str, &str); 2] = [(FAILED_TAG, "diagnostics"), (BATTERY_TAG, "power")];

/// What a left click on notice (`id`, `revision`) opens: its tab, when the click runs the notice's
/// `default` action and the notice is one of the table's (the failed units' and the battery's). It
/// asks the path a module's left click takes: `open_tab` is `[actions] open_tab` (the command with
/// `{tab}` replaced when set, else the managed window). Read before the click is applied: invoking
/// a notice closes it, and its tag with it.
pub fn click_action(center: &Center, id: u32, revision: u32, open_tab: &[String]) -> Option<Action> {
    if !activation(center.entry(id), revision).invokes() {
        return None;
    }
    let tag = center.tag(id)?;
    let tab = TAB_OF_TAG.iter().find(|(t, _)| *t == tag).map(|(_, tab)| *tab)?;
    if open_tab.is_empty() {
        return Some(Action::Center(CenterAsk { tab: Some(tab.to_string()), then: None }));
    }
    checked(Argv::new(open_tab.to_vec()).and_then(|a| a.substitute(&[("{tab}", tab)]))).map(Action::Run)
}
