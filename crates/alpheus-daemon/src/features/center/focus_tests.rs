//! A window that could not be focused is said so.

use super::{Center, GRACE, Setup};
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::temp_path::TempPath;
use alpheus_compositor::state::{compositor_state::CompositorState, toplevel::Toplevel};

#[test]
fn a_focus_that_does_not_start_is_an_error_reply() {
    // Nothing but the terminal is programmed: the focus command is not found.
    let exec = FakeExecutor::new();
    exec.watch_ok("foot", None);
    let dir = TempPath::dir("center-focus-failed");
    let terminal = ["foot", "-e"].map(String::from);
    let focus = ["alpheus-wm", "focus-window", "{window}"].map(String::from);
    let now = std::time::Instant::now();
    let setup = |now| Setup { exec: &exec, dir: &dir, spawner: Spawner::Detached, terminal: &terminal, focus: &focus, colors: None, now };
    let mut center = Center::new();
    center.press(&setup(now), &CenterAsk { tab: None, then: None }, None);
    let window =
        Toplevel { selector: "id:7".into(), class: "alpheus".into(), title: "t".into(), workspace: "1".into(), focused: false, pid: None };
    let seen = CompositorState { toplevels: vec![window], ..Default::default() };
    let failed = Reply::Error("the window could not be focused".into());
    for (i, tab) in [None, Some("sound".to_string())].into_iter().enumerate() {
        let later = now + GRACE * (2 + i as u32);
        assert_eq!(center.press(&setup(later), &CenterAsk { tab: tab.clone(), then: None }, Some(&seen)), failed, "{tab:?}");
    }
    assert_eq!(exec.calls().iter().filter(|c| c.starts_with("alpheus-wm")).count(), 2, "both ways tried it");
}
