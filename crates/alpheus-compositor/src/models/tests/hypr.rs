use crate::models::hypr::effect::Effect;
use crate::models::hypr::event::{Event, parse_line};
use crate::models::hypr::responses::Responses;
use crate::models::hypr::snapshot::Snapshot;
use crate::models::hypr::{CAST_HOLD, Model};
use crate::state::compositor_state::CompositorState;
use crate::state::window::Window;
use crate::state::workspace::Workspace;

#[test]
fn screencast_events_set_casting() {
    assert_eq!(parse_line("screencast>>1,monitor"), Event::Screencast(true));
    assert_eq!(parse_line("screencastv2>>0,window,0xabc"), Event::Screencast(false));
    assert_eq!(parse_line("screencast>>x"), Event::Ignore);
    assert_eq!(parse_line("screencast>>"), Event::Ignore);
    assert_eq!(parse_line("screencastv2>>2,monitor,eDP-1"), Event::Ignore);
    let mut m = Model::default();
    assert_eq!(m.apply(&Event::Screencast(true)), Effect::Changed);
    let s = m.state();
    assert!(s.casting);
    assert_eq!(s.cast_hold, CAST_HOLD);
    assert_eq!(m.apply(&Event::Screencast(true)), Effect::Nothing, "v1 then v2: one flip");
    assert_eq!(m.apply(&Event::Screencast(false)), Effect::Changed);
    assert!(!m.state().casting);
    assert_eq!(m.apply(&Event::Screencast(false)), Effect::Nothing);
}

const MONITORS: &str = include_str!("../../../tests/fixtures/hypr-monitors.json");
const WORKSPACES: &str = include_str!("../../../tests/fixtures/hypr-workspaces.json");
const CLIENTS: &str = include_str!("../../../tests/fixtures/hypr-clients.json");
const ACTIVE: &str = include_str!("../../../tests/fixtures/hypr-activewindow.json");
const EVENTS: &str = include_str!("../../../tests/fixtures/hypr-events.txt");

fn model_from_fixture() -> Model {
    let s = Snapshot::parse(&Responses { monitors: MONITORS, workspaces: WORKSPACES, clients: CLIENTS, active: ACTIVE }).unwrap();
    let mut m = Model::default();
    m.set_snapshot(s);
    m
}

fn workspace<'a>(e: &'a CompositorState, name: &str) -> &'a Workspace {
    e.workspaces.iter().find(|w| w.name == name).unwrap_or_else(|| panic!("workspace {name} missing: {e:?}"))
}

#[test]
fn snapshot_from_fixture() {
    let e = model_from_fixture().state();
    assert_eq!(e.workspaces.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
    let w1 = workspace(&e, "1");
    assert_eq!((w1.output.as_str(), w1.windows, w1.visible, w1.focused), ("eDP-1", 0, true, false));
    let w2 = workspace(&e, "2");
    assert_eq!((w2.output.as_str(), w2.windows, w2.visible, w2.focused), ("HDMI-A-1", 1, true, true));
    let w3 = workspace(&e, "3");
    assert_eq!((w3.output.as_str(), w3.windows, w3.visible, w3.focused, w3.reference.as_str()), ("DVI-I-1", 2, true, false, "3"));
    assert!(e.workspaces.iter().all(|w| !w.urgent));
    assert_eq!(e.window, Some(Window { class: "firefox".into(), title: "Page web — Mozilla Firefox".into() }));
}

#[test]
fn stream_lines() {
    let f = |c: &str, t: &str| Event::ActiveWindow(Some(Window { class: c.into(), title: t.into() }));
    assert_eq!(parse_line("activewindow>>firefox,Title, with, commas"), f("firefox", "Title, with, commas"));
    assert_eq!(parse_line("activewindow>>,"), Event::ActiveWindow(None));
    assert_eq!(parse_line("activewindowv2>>583D9C60DA90"), Event::Focus(Some("583d9c60da90".into())));
    assert_eq!(parse_line("activewindowv2>>"), Event::Focus(None));
    assert_eq!(parse_line("windowtitlev2>>583d9c60da90,a,b"), Event::Title { address: "583d9c60da90".into(), title: "a,b".into() });
    assert_eq!(parse_line("urgent>>0x583d9d5fd540"), Event::Urgent("583d9d5fd540".into()));
    assert_eq!(parse_line("closewindow>>583d9c8a1b20"), Event::Closed("583d9c8a1b20".into()));
    for s in [
        "openwindow>>1,2,a,b",
        "workspacev2>>3,3",
        "focusedmonv2>>DVI-I-1,3",
        "monitorremovedv2>>2,DVI-I-1,x",
        "renameworkspace>>3,web",
        "configreloaded>>", // Hyprland config reload: state to reread
    ] {
        assert_eq!(parse_line(s), Event::Structure, "{s}");
    }
    for s in ["windowtitle>>583d9c60da90", "bell>>x", "no separator", ""] {
        assert_eq!(parse_line(s), Event::Ignore, "{s}");
    }
}

#[test]
fn fixture_stream_applied() {
    let mut m = model_from_fixture();
    let mut effects = Vec::new();
    for l in EVENTS.lines() {
        effects.push(m.apply(&parse_line(l)));
        if l.starts_with("activewindowv2>>583d9c60da90") {
            assert_eq!(m.state().window.unwrap().title, "Autre page — Mozilla Firefox");
        }
        if l.starts_with("urgent>>") {
            assert!(workspace(&m.state(), "3").urgent, "urgent window on workspace 3");
        }
    }
    assert!(effects.contains(&Effect::Reread) && effects.contains(&Effect::Changed));
    let e = m.state();
    assert_eq!(e.window.as_ref().unwrap().class, "Alacritty");
    assert!(workspace(&e, "3").urgent, "another window taking focus does not clear urgency");
}

#[test]
fn urgency_cleared_when_the_window_gets_focus() {
    let mut m = model_from_fixture();
    assert_eq!(m.apply(&Event::Urgent("583d9d5fd540".into())), Effect::Changed);
    assert!(workspace(&m.state(), "3").urgent);
    assert_eq!(m.apply(&Event::Focus(Some("583d9d5fd540".into()))), Effect::Changed);
    assert!(!workspace(&m.state(), "3").urgent);
    assert_eq!(m.apply(&Event::Urgent("583d9d5fd540".into())), Effect::Nothing, "active window: not urgent");
}

#[test]
fn special_workspaces_hidden_named_workspaces_reachable() {
    let workspaces = r#"[{"id": -98, "name": "special:magic", "monitor": "eDP-1", "windows": 1},
                          {"id": -1337, "name": "web", "monitor": "eDP-1", "windows": 2},
                          {"id": 1, "name": "1", "monitor": "eDP-1", "windows": 0}]"#;
    let monitors = r#"[{"name": "eDP-1", "focused": true, "activeWorkspace": {"id": 1, "name": "1"}}]"#;
    let s = Snapshot::parse(&Responses { monitors, workspaces, clients: "[]", active: "{}" }).unwrap();
    let mut m = Model::default();
    m.set_snapshot(s);
    let e = m.state();
    let r: Vec<(&str, &str)> = e.workspaces.iter().map(|w| (w.name.as_str(), w.reference.as_str())).collect();
    assert_eq!(r, [("1", "1"), ("web", "name:web")]);
    assert_eq!(e.window, None);
}

/// (selector, class, title, workspace, focused) of each toplevel.
fn toplevels(e: &CompositorState) -> Vec<(&str, &str, &str, &str, bool)> {
    e.toplevels.iter().map(|t| (t.selector.as_str(), t.class.as_str(), t.title.as_str(), t.workspace.as_str(), t.focused)).collect()
}

#[test]
fn toplevels_from_clients_focused_last() {
    let e = model_from_fixture().state();
    assert_eq!(
        toplevels(&e),
        [
            ("address:0x583d9d5fd540", "firefox", "Page web — Mozilla Firefox", "3", false),
            ("address:0x583d9c701c60", "Alacritty", "~/projets — zsh", "3", false),
            ("address:0x583d9c60da90", "firefox", "Page web — Mozilla Firefox", "2", true),
        ],
        "focusHistoryID order (1, 2), the focused one (0) last"
    );
}

#[test]
fn a_toplevel_carries_its_pid() {
    let e = model_from_fixture().state();
    assert_eq!(e.toplevels.iter().map(|t| t.pid).collect::<Vec<_>>(), [Some(4242), Some(4243), Some(4242)]);
}

#[test]
fn focus_moves_the_window_last_without_a_reread() {
    let mut m = model_from_fixture();
    assert_eq!(m.apply(&Event::Focus(Some("583d9c701c60".into()))), Effect::Changed, "the order changed: published without a reread");
    let e = m.state();
    let order: Vec<&str> = e.toplevels.iter().map(|t| t.selector.as_str()).collect();
    assert_eq!(order, ["address:0x583d9c60da90", "address:0x583d9d5fd540", "address:0x583d9c701c60"], "previously focused first");
    assert!(e.toplevels[2].focused && !e.toplevels[0].focused);
    // A second focus change: the window focused just before comes first
    // (alt-tab), not the snapshot's old order.
    assert_eq!(m.apply(&Event::Focus(Some("583d9d5fd540".into()))), Effect::Changed);
    let e = m.state();
    let order: Vec<&str> = e.toplevels.iter().map(|t| t.selector.as_str()).collect();
    assert_eq!(order, ["address:0x583d9c701c60", "address:0x583d9c60da90", "address:0x583d9d5fd540"], "most recent first");
    // Focusing the same window again: neither the order nor the focus
    // moves, so nothing is published.
    assert_eq!(m.apply(&Event::Focus(Some("583d9d5fd540".into()))), Effect::Nothing, "already focused and already first: no change");
}

#[test]
fn focus_null_keeps_the_most_recent_window_last() {
    // A layer-shell surface (the launcher) grabbing exclusive focus can
    // make Hyprland report no active window at all (`activewindowv2>>`
    // with an empty address): the previously focused window must stay
    // last, not jump back to the front.
    let mut m = model_from_fixture();
    assert_eq!(m.apply(&Event::Focus(Some("583d9c701c60".into()))), Effect::Changed, "focus 1");
    assert_eq!(m.apply(&Event::Focus(Some("583d9d5fd540".into()))), Effect::Changed, "focus 2");
    assert_eq!(m.apply(&Event::Focus(None)), Effect::Changed, "focus null");
    let e = m.state();
    let order: Vec<&str> = e.toplevels.iter().map(|t| t.selector.as_str()).collect();
    assert_eq!(order, ["address:0x583d9c701c60", "address:0x583d9c60da90", "address:0x583d9d5fd540"], "order still ends with 2");
    assert!(!e.toplevels.iter().any(|t| t.focused), "nothing flagged focused once activewindow is empty");
}

#[test]
fn a_focus_change_between_same_titled_windows_is_published() {
    // Two windows sharing class and title (e.g. two Firefox tabs with
    // the same page title): `ActiveWindow` alone cannot tell them apart,
    // so `Focus` must be the one that notices the order and the
    // `focused` flag moved.
    let clients = r#"[
            {"address": "0x1a", "mapped": true, "workspace": {"id": 1, "name": "1"}, "class": "firefox", "title": "same", "focusHistoryID": 0},
            {"address": "0x1b", "mapped": true, "workspace": {"id": 1, "name": "1"}, "class": "firefox", "title": "same", "focusHistoryID": 1}
        ]"#;
    let monitors = r#"[{"name": "eDP-1", "focused": true, "activeWorkspace": {"id": 1, "name": "1"}}]"#;
    let workspaces = r#"[{"id": 1, "name": "1", "monitor": "eDP-1", "windows": 2}]"#;
    let active = r#"{"address": "0x1a", "class": "firefox", "title": "same"}"#;
    let s = Snapshot::parse(&Responses { monitors, workspaces, clients, active }).unwrap();
    let mut m = Model::default();
    m.set_snapshot(s);
    let e = m.state();
    assert_eq!(
        toplevels(&e),
        [("address:0x1b", "firefox", "same", "1", false), ("address:0x1a", "firefox", "same", "1", true)],
        "0x1a focused (focusHistoryID 0), listed last"
    );

    assert_eq!(m.apply(&Event::Focus(Some("1b".into()))), Effect::Changed, "alt-tab to the other, identically titled window");
    let e = m.state();
    assert_eq!(toplevels(&e), [("address:0x1a", "firefox", "same", "1", false), ("address:0x1b", "firefox", "same", "1", true)]);

    assert_eq!(m.apply(&Event::Focus(Some("1b".into()))), Effect::Nothing, "already focused: nothing moved");
}

#[test]
fn unmapped_and_special_clients_are_not_listed() {
    let clients = r#"[
            {"address": "0x1e", "mapped": true, "workspace": {"id": 1, "name": "1"}, "class": "foot", "title": "e", "focusHistoryID": -1},
            {"address": "0x1a", "mapped": true, "workspace": {"id": 1, "name": "1"}, "class": "foot", "title": "a", "focusHistoryID": 1},
            {"address": "0x1b", "mapped": false, "workspace": {"id": 1, "name": "1"}, "class": "foot", "title": "b", "focusHistoryID": 2},
            {"address": "0x1c", "mapped": true, "workspace": {"id": -98, "name": "special:magic"}, "class": "foot", "title": "c", "focusHistoryID": 3},
            {"address": "0x1d", "workspace": {"id": -1337, "name": "web"}, "class": "firefox", "title": "d"}
        ]"#;
    let monitors = r#"[{"name": "eDP-1", "focused": true, "activeWorkspace": {"id": 1, "name": "1"}}]"#;
    let workspaces = r#"[{"id": 1, "name": "1", "monitor": "eDP-1", "windows": 2}]"#;
    let s = Snapshot::parse(&Responses { monitors, workspaces, clients, active: "{}" }).unwrap();
    let mut m = Model::default();
    m.set_snapshot(s);
    let e = m.state();
    assert_eq!(
        toplevels(&e),
        [
            ("address:0x1e", "foot", "e", "1", false),
            ("address:0x1d", "firefox", "d", "web", false),
            ("address:0x1a", "foot", "a", "1", false)
        ],
        "unmapped and special:magic left out; no active window reported: 1a (the most recently used \
             by focusHistoryID) kept last, as if still focused"
    );
}

#[test]
fn a_background_title_change_is_kept_silently() {
    let mut m = model_from_fixture();
    let e = Event::Title { address: "583d9c701c60".into(), title: "vim notes.md".into() };
    assert_eq!(m.apply(&e), Effect::Nothing, "not the active window: no extra publication");
    let s = m.state();
    let t = s.toplevels.iter().find(|t| t.selector == "address:0x583d9c701c60").unwrap();
    assert_eq!(t.title, "vim notes.md", "published with the next state");
    assert_eq!(s.window.unwrap().title, "Page web — Mozilla Firefox", "the bar's title unchanged");
    let e = Event::Title { address: "583d9c60da90".into(), title: "Other".into() };
    assert_eq!(m.apply(&e), Effect::Changed, "the active window's title: as before");
    assert_eq!(m.state().toplevels[2].title, "Other");
}

#[test]
fn unreadable_json_named_error() {
    let r = Snapshot::parse(&Responses { monitors: "not json", workspaces: "[]", clients: "[]", active: "{}" });
    assert!(r.unwrap_err().contains("j/monitors"));
}
