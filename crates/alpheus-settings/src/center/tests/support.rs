//! What the press's tests share: windows, a compositor's state, an ask and what is seen.

use crate::center::seen::Seen;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_compositor::state::{compositor_state::CompositorState, toplevel::Toplevel};

pub(super) fn top(selector: &str, class: &str, focused: bool) -> Toplevel {
    Toplevel { selector: selector.into(), class: class.into(), title: "t".into(), workspace: "1".into(), focused, pid: None }
}

pub(super) fn state(tops: Vec<Toplevel>) -> CompositorState {
    CompositorState { toplevels: tops, ..Default::default() }
}

pub(super) fn ask(tab: Option<&str>) -> CenterAsk {
    CenterAsk { tab: tab.map(String::from), then: None }
}

pub(super) fn seen(ours_alive: bool, compositor: Option<&CompositorState>, busy: bool) -> Seen<'_> {
    Seen { ours_alive, ours_pid: None, compositor, busy, young: false }
}

pub(super) fn top_pid(selector: &str, focused: bool, pid: u32) -> Toplevel {
    Toplevel { pid: Some(pid), ..top(selector, "alpheus", focused) }
}
