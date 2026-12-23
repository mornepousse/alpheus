use crate::models::mango::watch::Watch;
use crate::models::mango::{MAX_CLIENTS, MAX_OUTPUTS, MAX_TAGS, Model};
use crate::state::compositor_state::CompositorState;
use crate::state::nesting::MAX_NESTING;
use crate::state::window::Window;
use alpheus_base::text::clean;

const MONITORS: &str = include_str!("../../../tests/fixtures/mango-all-monitors.json");
const CLIENTS: &str = include_str!("../../../tests/fixtures/mango-all-clients.json");
const WATCH: &str = include_str!("../../../tests/fixtures/mango-watch-monitors.jsonl");
const OVERVIEW: &str = include_str!("../../../tests/fixtures/mango-monitors-overview.json");
const URGENT: &str = include_str!("../../../tests/fixtures/mango-monitors-urgent.json");
const MULTI: &str = include_str!("../../../tests/fixtures/mango-monitors-multi.json");
const NULL_MONITORS: &str = include_str!("../../../tests/fixtures/mango-monitors-appid-null.json");
const NULL_CLIENTS: &str = include_str!("../../../tests/fixtures/mango-clients-appid-null.json");
const SEVERAL_TAGS: &str = include_str!("../../../tests/fixtures/mango-clients-several-tags.json");
const ERROR: &str = include_str!("../../../tests/fixtures/mango-error.json");
const UNKNOWN: &str = include_str!("../../../tests/fixtures/mango-unknown-fields.json");
const LAYOUT_FR: &str = include_str!("../../../tests/fixtures/mango-monitors-layout-fr.json");

fn model(monitors: &str, clients: &str) -> Model {
    fed(Model::default(), monitors, clients)
}

fn fed(mut m: Model, monitors: &str, clients: &str) -> Model {
    m.apply(Watch::Monitors, monitors).unwrap();
    m.apply(Watch::Clients, clients).unwrap();
    m
}

/// (layout, mode) of the state of a keyboard model fed `monitors`.
fn keyboard(monitors: &str) -> (Option<String>, Option<String>) {
    let e = fed(Model::new(true), monitors, CLIENTS).state();
    (e.layout, e.mode)
}

fn some(layout: &str, mode: &str) -> (Option<String>, Option<String>) {
    (Some(layout.into()), Some(mode.into()))
}

#[test]
fn mango_the_monitors_carry_keymode_and_keyboardlayout() {
    assert_eq!(keyboard(MONITORS), some("English (US)", "default"));
}

/// The active monitor's, not the first's: Mango keeps one per monitor.
#[test]
fn mango_layout_comes_from_the_active_monitor() {
    assert_eq!(keyboard(LAYOUT_FR), some("French (AZERTY)", "resize"));
    let none_active = LAYOUT_FR.replace("\"name\": \"eDP-1\", \"active\": true", "\"name\": \"eDP-1\", \"active\": false");
    assert_ne!(none_active, LAYOUT_FR);
    assert_eq!(keyboard(&none_active), some("English (US)", "default"), "no active monitor: the first's");
}

/// Without the keyboard module nothing is published: a layout change alone changes no state.
#[test]
fn mango_without_keyboard_publishes_no_layout_nor_mode() {
    for monitors in [MONITORS, LAYOUT_FR] {
        let e = model(monitors, CLIENTS).state();
        assert_eq!((e.layout, e.mode), (None, None));
    }
}

#[test]
fn mango_a_snapshot_without_the_fields_gives_none() {
    assert_eq!(keyboard(MULTI), (None, None));
    let mut m = Model::new(true);
    assert_eq!(m.apply(Watch::Monitors, UNKNOWN), Ok(()));
    m.apply(Watch::Clients, CLIENTS).unwrap();
    assert_eq!(m.state().layout, None, "keymode alone: no layout");
    assert_eq!(m.state().mode.as_deref(), Some("default"));
    let empty = MONITORS.replace("\"English (US)\"", "\"\"").replace("\"keymode\": \"default\"", "\"keymode\": null");
    assert_eq!(keyboard(&empty), (None, None), "an empty or null name: None");
}

#[test]
fn mango_layout_is_cleaned_and_capped() {
    let name = format!("{}\\u0007{}", "x".repeat(10), "y".repeat(1990));
    let monitors = MONITORS.replace("\"keyboardlayout\": \"English (US)\"", &format!("\"keyboardlayout\": \"{name}\""));
    assert_ne!(monitors, MONITORS);
    let (layout, _) = keyboard(&monitors);
    let expected = clean(&format!("{}\u{7}{}", "x".repeat(10), "y".repeat(1990)));
    assert_eq!(expected.chars().count(), alpheus_base::text::MAX_TEXT);
    assert!(expected.starts_with("xxxxxxxxxxy"), "the control character removed: {expected}");
    assert_eq!(layout, Some(expected));
}

/// (name, output, windows, urgent, visible, focused) of each workspace.
fn summary(e: &CompositorState) -> Vec<(String, String, u16, bool, bool, bool)> {
    e.workspaces.iter().map(|w| (w.name.clone(), w.output.clone(), w.windows, w.urgent, w.visible, w.focused)).collect()
}

fn w(name: &str, output: &str, n: u16, u: bool, v: bool, fo: bool) -> (String, String, u16, bool, bool, bool) {
    (name.into(), output.into(), n, u, v, fo)
}

/// (selector, class, title, workspace, focused) of each toplevel.
fn toplevels(e: &CompositorState) -> Vec<(String, String, String, String, bool)> {
    e.toplevels.iter().map(|t| (t.selector.clone(), t.class.clone(), t.title.clone(), t.workspace.clone(), t.focused)).collect()
}

fn t(selector: &str, class: &str, title: &str, workspace: &str, focused: bool) -> (String, String, String, String, bool) {
    (selector.into(), class.into(), title.into(), workspace.into(), focused)
}

/// One workspace per (output, tag) in the monitors' order, an empty tag that is
/// neither active nor urgent hidden, `reference` the index; on the real capture.
#[test]
fn tags_per_output_from_the_real_capture() {
    let e = model(MONITORS, CLIENTS).state();
    assert_eq!(summary(&e), [w("1", "HDMI-A-1", 2, false, true, true), w("3", "eDP-1", 2, false, true, false)]);
    assert_eq!(e.workspaces.iter().map(|w| w.reference.as_str()).collect::<Vec<_>>(), ["1", "3"]);
    assert_eq!(e.window, Some(Window { class: "Alacritty".into(), title: "Terminal 2".into() }));
    assert_eq!(e.focused_output(), Some("HDMI-A-1"));
    assert_eq!(model(WATCH.lines().next().unwrap(), CLIENTS).state(), e, "a watch line maps like the get reply");
}

#[test]
fn several_active_tags_are_all_visible() {
    let e = model(MULTI, CLIENTS).state();
    assert_eq!(
        summary(&e),
        [w("1", "HDMI-A-1", 1, false, true, false), w("2", "HDMI-A-1", 0, false, true, false), w("3", "eDP-1", 1, false, true, true)],
        "both of HDMI-A-1's active tags visible (the empty one too); focused only on the active output"
    );
    assert_eq!(e.window.unwrap().title, "Editor");
}

#[test]
fn urgent_tags_are_shown_and_empty_ones_hidden() {
    let e = model(URGENT, CLIENTS).state();
    assert_eq!(
        summary(&e),
        [w("1", "eDP-1", 1, false, true, true), w("2", "eDP-1", 1, true, false, false), w("3", "eDP-1", 0, true, false, false)],
        "tag 3 is empty but urgent: shown; tag 4 is empty, inactive, not urgent: hidden"
    );
}

/// `active_tags` [0] or empty is the overview: no tag visible, tag 0 never listed.
#[test]
fn the_overview_shows_no_tag_visible_and_never_tag_0() {
    let expected = [w("1", "HDMI-A-1", 2, false, false, false), w("2", "HDMI-A-1", 1, false, false, false)];
    let e = model(OVERVIEW, CLIENTS).state();
    assert_eq!(summary(&e), expected);
    assert_eq!(e.focused_output(), None);
    let empty = OVERVIEW.replace("\"active_tags\":[0]", "\"active_tags\":[]");
    assert_ne!(empty, OVERVIEW);
    assert_eq!(summary(&model(&empty, CLIENTS).state()), expected, "an empty active_tags is the overview too");
    let none = OVERVIEW.replace("\"active_tags\":[0],", "");
    assert_eq!(summary(&model(&none, CLIENTS).state()), expected, "absent: empty");
}

/// In the overview, an output with no window and
/// nothing urgent keeps its lowest tag as a placeholder (not visible, empty), so its bar never
/// falls back to the other output's tags (`workspaces_of`), where a click would act there.
#[test]
fn an_empty_output_in_the_overview_keeps_one_tag_of_its_own() {
    let first = OVERVIEW.trim().strip_prefix(r#"{"monitors":["#).and_then(|s| s.strip_suffix("]}")).unwrap();
    let tag = |i: u32| format!(r#"{{"index":{i},"is_active":{},"is_urgent":false,"client_count":0}}"#, i == 2);
    let tags = (0..=3).map(tag).collect::<Vec<_>>().join(",");
    let second = format!(r#"{{"name":"eDP-1","active":false,"tag_num":3,"tags":[{tags}],"active_tags":[0],"active_client":null}}"#);
    let e = model(&format!(r#"{{"monitors":[{first},{second}]}}"#), CLIENTS).state();
    assert_eq!(
        summary(&e),
        [w("1", "HDMI-A-1", 2, false, false, false), w("2", "HDMI-A-1", 1, false, false, false), w("1", "eDP-1", 0, false, false, false)]
    );
    let names = |o: &str| e.workspaces_of(o).iter().map(|w| (w.name.clone(), w.output.clone())).collect::<Vec<_>>();
    assert_eq!(names("eDP-1"), [("1".to_string(), "eDP-1".to_string())], "its own tag only");
    assert_eq!(names("HDMI-A-1").len(), 2);
}

/// Several active tags on the focused output are all visible and all focused.
#[test]
fn several_active_tags_on_the_focused_output_are_all_focused() {
    let focused = MULTI
        .replace("\"name\":\"HDMI-A-1\",\"active\":false", "\"name\":\"HDMI-A-1\",\"active\":true")
        .replace("\"name\":\"eDP-1\",\"active\":true", "\"name\":\"eDP-1\",\"active\":false");
    assert_ne!(focused, MULTI);
    let e = model(&focused, CLIENTS).state();
    assert_eq!(
        summary(&e),
        [w("1", "HDMI-A-1", 1, false, true, true), w("2", "HDMI-A-1", 0, false, true, true), w("3", "eDP-1", 1, false, true, false)]
    );
    assert_eq!(e.focused_output(), Some("HDMI-A-1"));
    assert_eq!(e.window.unwrap().title, "Notes");
}

/// The window is the active client of the output with `active: true`, or none.
#[test]
fn the_title_is_the_focused_outputs_active_client() {
    let swapped = MONITORS
        .replace("\"name\": \"HDMI-A-1\", \"active\": true", "\"name\": \"HDMI-A-1\", \"active\": false")
        .replace("\"name\": \"eDP-1\", \"active\": false", "\"name\": \"eDP-1\", \"active\": true");
    assert_ne!(swapped, MONITORS);
    let e = model(&swapped, CLIENTS).state();
    assert_eq!(e.window, Some(Window { class: "Alacritty".into(), title: "Terminal 1".into() }));
    assert_eq!(e.focused_output(), Some("eDP-1"));
    let none = MONITORS.replace("\"name\": \"HDMI-A-1\", \"active\": true", "\"name\": \"HDMI-A-1\", \"active\": false");
    assert_eq!(model(&none, CLIENTS).state().window, None, "no active output: no window");
}

/// Clients `ids` (all on tag 1), the one `focused` flagged.
fn clients(ids: &[u64], focused: Option<u64>) -> String {
    let one = |id: &u64| format!(r#"{{"id":{id},"title":"w{id}","appid":"foot","tags":[1],"is_focused":{}}}"#, Some(*id) == focused);
    format!(r#"{{"clients":[{}]}}"#, ids.iter().map(one).collect::<Vec<_>>().join(","))
}

/// Mango gives no focus history; the model keeps one and orders as
/// Hyprland does: the previous window first, older ones next, never-focused windows after
/// them in the snapshot's order, the focused one last. While nothing is focused (the launcher holds the keyboard), the most recent stays last.
#[test]
fn mru_order_never_focused_first_focused_last() {
    let mut m = Model::default();
    m.apply(Watch::Monitors, MONITORS).unwrap();
    let order = |m: &Model| m.state().toplevels.iter().map(|t| t.selector.clone()).collect::<Vec<_>>();
    m.apply(Watch::Clients, &clients(&[1, 2, 3], Some(2))).unwrap();
    assert_eq!(order(&m), ["id:1", "id:3", "id:2"]);
    m.apply(Watch::Clients, &clients(&[1, 2, 3], Some(3))).unwrap();
    assert_eq!(order(&m), ["id:2", "id:1", "id:3"], "2, the previous one, first (alt-tab)");
    m.apply(Watch::Clients, &clients(&[1, 2, 3], Some(1))).unwrap();
    assert_eq!(order(&m), ["id:3", "id:2", "id:1"]);
    m.apply(Watch::Clients, &clients(&[1, 2, 3], Some(1))).unwrap();
    assert_eq!(order(&m), ["id:3", "id:2", "id:1"], "the same focus again changes nothing");
    m.apply(Watch::Clients, &clients(&[1, 3], Some(1))).unwrap();
    assert_eq!(order(&m), ["id:3", "id:1"], "2 closed: dropped from the history");
    assert_eq!(m.mru, [3, 1], "the history itself no longer holds 2");
    m.apply(Watch::Clients, &clients(&[1, 3], None)).unwrap();
    assert_eq!(order(&m), ["id:3", "id:1"], "nothing focused: 1, the most recent, stays last");
    assert!(!m.state().toplevels.iter().any(|t| t.focused));
    m.apply(Watch::Clients, &clients(&[1, 3, 4], Some(3))).unwrap();
    assert_eq!(order(&m), ["id:1", "id:4", "id:3"], "1 previous first, 4 never focused next");
    assert_eq!(
        toplevels(&model(MONITORS, CLIENTS).state()),
        [
            t("id:28", "Alacritty", "Terminal 1", "3", false),
            t("id:24", "Alacritty", "Terminal 3", "1", false),
            t("id:2", "Alacritty", "Terminal 4", "3", false),
            t("id:26", "Alacritty", "Terminal 2", "1", true),
        ],
        "the real capture: 26 focused last, the others never focused, in the snapshot's order"
    );
}

#[test]
fn a_toplevel_carries_its_pid_when_mango_gives_one() {
    let e = model(MONITORS, CLIENTS).state();
    let pid = |id: &str| e.toplevels.iter().find(|t| t.selector == id).map(|t| t.pid);
    assert_eq!((pid("id:26"), pid("id:28"), pid("id:24")), (Some(Some(1001)), Some(Some(1000)), Some(Some(1002))));
    // A client with no pid: none, never a guess.
    assert_eq!(model(NULL_MONITORS, NULL_CLIENTS).state().toplevels[0].pid, None);
}

#[test]
fn appid_null_gives_an_empty_class() {
    let e = model(NULL_MONITORS, NULL_CLIENTS).state();
    assert_eq!(e.window, Some(Window { class: String::new(), title: "Untitled".into() }));
    assert_eq!(toplevels(&e), [t("id:7", "", "Untitled", "2", true)]);
}

#[test]
fn a_client_on_several_tags_is_listed_under_its_first() {
    assert_eq!(
        toplevels(&model(MONITORS, SEVERAL_TAGS).state()),
        [
            t("id:9", "org.example.Notes", "Sticky note", "4", false),
            t("id:10", "org.example.Clock", "Everywhere", "", false),
            t("id:11", "org.example.Plain", "Plain", "1", false),
        ],
        "the first of `tags` as given; none: empty; a client without an id skipped"
    );
}

#[test]
fn unknown_fields_are_ignored() {
    let e = model(UNKNOWN, r#"{"clients":[{"id":3,"title":"Editor","appid":"org.example.Editor","tags":[1],"is_focused":true,"brand_new":{"x":[1]}}],"version":"0.19.0"}"#).state();
    assert_eq!(summary(&e), [w("1", "HDMI-A-1", 1, false, true, true)]);
    assert_eq!(e.window, Some(Window { class: "org.example.Editor".into(), title: "Editor".into() }));
    assert_eq!(toplevels(&e), [t("id:3", "org.example.Editor", "Editor", "1", true)]);
}

/// An `{"error":…}` reply or a line that is not JSON is an error (the source ends
/// the session on it); the model keeps what it had.
#[test]
fn error_replies_and_unreadable_lines_are_errors() {
    let mut m = model(MONITORS, CLIENTS);
    let before = m.state();
    for watch in [Watch::Monitors, Watch::Clients] {
        let e = m.apply(watch, ERROR).unwrap_err();
        assert!(e.contains("mango refused") && e.contains("unknown command"), "{e}");
        assert!(m.apply(watch, "not json").unwrap_err().contains("unreadable mango line"));
        let secret =
            m.apply(watch, r#"{"clients":[{"title":"x","tags":"hunter2"}],"monitors":[{"name":"hunter2","tags":"hunter2"}]}"#).unwrap_err();
        assert!(secret.contains("unreadable mango line") && !secret.contains("hunter2"), "no line content in the error: {secret}");
        assert!(m.apply(watch, "42").unwrap_err().contains("unreadable mango line"), "not an object");
    }
    assert!(m.apply(Watch::Monitors, CLIENTS).unwrap_err().contains("without \"monitors\""));
    assert!(m.apply(Watch::Clients, MONITORS).unwrap_err().contains("without \"clients\""));
    assert_eq!(m.state(), before, "nothing kept from a refused line");
    let long = format!(r#"{{"error":"{}"}}"#, "x".repeat(10_000));
    assert!(m.apply(Watch::Monitors, &long).unwrap_err().len() < 400, "the refusal's text is capped");
}

/// A line nested past MAX_NESTING is unreadable, refused before serde_json recurses into it (a
/// debug daemon would overflow the compositor thread's 256 KiB stack); one at the bound is read.
#[test]
fn a_line_nested_past_max_nesting_is_refused_before_parsing() {
    let nested = |n: usize| format!(r#"{{"clients":[],"x":{}0{}}}"#, "[".repeat(n - 1), "]".repeat(n - 1));
    let h = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut m = Model::default();
            let at = m.apply(Watch::Clients, &nested(MAX_NESTING));
            let past = m.apply(Watch::Clients, &nested(MAX_NESTING + 1));
            let far = m.apply(Watch::Monitors, &nested(1000).replace("clients", "monitors"));
            (at, past, far)
        })
        .unwrap();
    let (at, past, far) = h.join().expect("no stack overflow on a 256 KiB stack");
    assert_eq!(at, Ok(()), "read at MAX_NESTING");
    assert_eq!(past.unwrap_err(), "unreadable mango line: nested past 90 levels");
    assert_eq!(far.unwrap_err(), "unreadable mango line: nested past 90 levels");
}

#[test]
fn ready_only_once_both_snapshots_arrived() {
    let mut m = Model::default();
    assert!(!m.ready());
    m.apply(Watch::Monitors, MONITORS).unwrap();
    assert!(!m.ready(), "monitors alone");
    m.apply(Watch::Clients, CLIENTS).unwrap();
    assert!(m.ready());
}

/// Bounds: 16 outputs, 32 tags per output, 512 clients; labels cleaned and capped.
#[test]
fn bounds_and_labels() {
    let tag = |i: u32| format!(r#"{{"index":{i},"is_active":{},"is_urgent":false,"client_count":1}}"#, i == 1);
    let tags = (1..=40).map(tag).collect::<Vec<_>>().join(",");
    let monitor = |n: u32| {
        format!(
            r#"{{"name":"OUT-{n}","active":{},"tag_num":40,"tags":[{tags}],"active_tags":[1],"active_client":{{"id":1,"title":"t","appid":"a"}}}}"#,
            n == 0
        )
    };
    let monitors = format!(r#"{{"monitors":[{}]}}"#, (0..20).map(monitor).collect::<Vec<_>>().join(","));
    let many: Vec<u64> = (1..=600).collect();
    let e = model(&monitors, &clients(&many, None)).state();
    assert_eq!(e.workspaces.len(), MAX_OUTPUTS * MAX_TAGS as usize, "16 outputs × 32 tags");
    assert_eq!(e.workspaces.iter().map(|w| w.output.as_str()).collect::<std::collections::BTreeSet<_>>().len(), 16);
    assert!(e.workspaces.iter().all(|w| w.reference.parse::<u32>().is_ok_and(|i| (1..=32).contains(&i))));
    assert_eq!(e.toplevels.len(), MAX_CLIENTS);
    let title = format!("{}\u{202e}{}", "x".repeat(100), "y".repeat(900));
    let line = format!(r#"{{"clients":[{{"id":1,"title":"{title}","appid":"a\u0007b","tags":[1],"is_focused":true}}]}}"#);
    let e = model(MONITORS, &line).state();
    assert_eq!(e.toplevels[0].title.chars().count(), alpheus_base::text::MAX_TEXT);
    assert!(!e.toplevels[0].title.contains('\u{202e}'));
    assert_eq!(e.toplevels[0].class, "ab", "a control character removed");
    let two_tags = MONITORS.replace("\"tag_num\": 10", "\"tag_num\": 2");
    assert_eq!(
        summary(&model(&two_tags, CLIENTS).state()),
        [w("1", "HDMI-A-1", 2, false, true, true), w("1", "eDP-1", 0, false, false, false)],
        "tag 3 is past eDP-1's tag_num: eDP-1 keeps only its placeholder"
    );
}
