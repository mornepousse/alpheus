//! Tests of the managed window's press: what each press does, from what is seen.

use super::*;
use alpheus_common::launcher_ipc::{CenterAsk, CenterThen};
use alpheus_compositor::state::{compositor_state::CompositorState, toplevel::Toplevel};

fn top(selector: &str, class: &str, focused: bool) -> Toplevel {
    Toplevel { selector: selector.into(), class: class.into(), title: "t".into(), workspace: "1".into(), focused, pid: None }
}

fn state(tops: Vec<Toplevel>) -> CompositorState {
    CompositorState { toplevels: tops, ..Default::default() }
}

fn ask(tab: Option<&str>) -> CenterAsk {
    CenterAsk { tab: tab.map(String::from), then: None }
}

fn seen(ours_alive: bool, compositor: Option<&CompositorState>, busy: bool) -> Seen<'_> {
    Seen { ours_alive, ours_pid: None, compositor, busy, young: false }
}

fn top_pid(selector: &str, focused: bool, pid: u32) -> Toplevel {
    Toplevel { pid: Some(pid), ..top(selector, "alpheus", focused) }
}

#[test]
fn no_child_no_window_is_ours() {
    // A window of the same app id the user opened while ours is closed: never focused nor closed.
    let c = state(vec![top("id:7", "alpheus", true), top("id:8", "firefox", false)]);
    assert_eq!(press(&ask(None), &seen(false, Some(&c), false)), Step::Start);
    assert_eq!(press(&ask(Some("network")), &seen(false, Some(&c), true)), Step::Start);
}

#[test]
fn a_child_that_ends_at_once_is_forgotten() {
    // footclient and the like: the started process is gone, so the next press starts again.
    let c = state(vec![top("id:7", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Close, "alive: its window is ours");
    assert_eq!(press(&ask(None), &seen(false, Some(&c), false)), Step::Start, "ended: nothing is ours");
}

#[test]
fn no_window_list_opens_a_new_window() {
    assert_eq!(press(&ask(None), &seen(true, None, false)), Step::Start);
    let c = state(vec![top("id:8", "firefox", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Start);
}

#[test]
fn an_unfocused_window_comes_to_the_front() {
    let c = state(vec![top("id:7", "alpheus", false), top("id:8", "firefox", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Focus { selector: "id:7".into() });
    assert_eq!(press(&ask(None), &seen(true, Some(&c), true)), Step::Focus { selector: "id:7".into() }, "busy does not matter");
}

#[test]
fn a_focused_window_closes() {
    let c = state(vec![top("id:7", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Close);
}

#[test]
fn a_busy_focused_window_is_not_closed() {
    let c = state(vec![top("id:7", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), true)), Step::Nothing);
}

#[test]
fn a_door_asking_for_a_tab_switches_it() {
    let c = state(vec![top("id:7", "alpheus", true)]);
    let step = press(&ask(Some("network")), &seen(true, Some(&c), false));
    assert_eq!(step, Step::FocusAndShow { selector: "id:7".into() });
    let c = state(vec![top("id:7", "alpheus", false)]);
    assert_eq!(press(&ask(Some("network")), &seen(true, Some(&c), true)), Step::FocusAndShow { selector: "id:7".into() });
}

#[test]
fn managed_argv_carries_the_ask() {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(managed_argv(&ask(None), "42-1"), v(&["alpheus", "--managed", "42-1"]));
    assert_eq!(managed_argv(&ask(Some("network")), "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "network"]));
    let preset = CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("usb".into())) };
    assert_eq!(managed_argv(&preset, "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "diagnostics", "--preset", "usb"]));
    let tool = CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("nmtui".into())) };
    assert_eq!(managed_argv(&tool, "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "network", "--tool", "nmtui"]));
}

#[test]
fn without_pids_the_focused_one_of_two_windows_is_ours() {
    // A compositor that gives no pid: the app id alone, the focused window first.
    let c = state(vec![top("id:7", "alpheus", false), top("id:9", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Close);
}

#[test]
fn a_window_with_a_foreign_pid_is_never_ours() {
    // A window of the app id left by a daemon that restarted, focused, and ours, behind it.
    let c = state(vec![top_pid("id:7", false, 100), top_pid("id:9", true, 999)]);
    let ours = |busy| Seen { ours_alive: true, ours_pid: Some(100), compositor: Some(&c), busy, young: false };
    assert_eq!(press(&ask(None), &ours(false)), Step::Focus { selector: "id:7".into() }, "ours is brought up, the foreign one not touched");
    assert_eq!(press(&ask(Some("network")), &ours(false)), Step::FocusAndShow { selector: "id:7".into() });
    let only_foreign = state(vec![top_pid("id:9", true, 999)]);
    let seen = Seen { ours_alive: true, ours_pid: Some(100), compositor: Some(&only_foreign), busy: false, young: false };
    assert_eq!(press(&ask(None), &seen), Step::Start, "a focused foreign window is not closed");
    let c = state(vec![top_pid("id:7", true, 100), top_pid("id:9", false, 999)]);
    let seen = Seen { ours_alive: true, ours_pid: Some(100), compositor: Some(&c), busy: false, young: false };
    assert_eq!(press(&ask(None), &seen), Step::Close, "ours focused: closed");
}

#[test]
fn a_known_pid_with_no_window_of_ours_starts_a_new_one() {
    // Pids given, but none is ours: never the app id alone.
    let c = state(vec![top_pid("id:9", false, 999)]);
    let seen = Seen { ours_alive: true, ours_pid: None, compositor: Some(&c), busy: false, young: false };
    assert_eq!(press(&ask(None), &seen), Step::Start);
}

#[test]
fn a_young_child_with_no_window_yet_waits() {
    let c = state(vec![]);
    let young = Seen { ours_alive: true, ours_pid: None, compositor: Some(&c), busy: false, young: true };
    assert_eq!(press(&ask(None), &young), Step::Wait);
    assert_eq!(press(&ask(Some("sound")), &young), Step::Show);
    // Once its window is listed, a young child is pressed like any other.
    let c = state(vec![top("id:7", "alpheus", true)]);
    let listed = Seen { compositor: Some(&c), ..young };
    assert_eq!(press(&ask(None), &listed), Step::Close);
}
