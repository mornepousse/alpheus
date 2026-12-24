//! Tests of `DndApp` and the pure helpers beside it: the one place the state is held, its timer
//! armed only while a timed do-not-disturb is on, the bounds of a requested end, the capture edges.
//! No clock and no daemon: each test passes the time it wants.
use super::end::dnd_end_unix;
use super::*;
use alpheus_common::launcher_ipc::verbs::dnd_end::DND_MAX_SECS;
use smithay_client_toolkit::reexports::calloop::EventLoop;
use std::time::Duration;

const UNTIMED: Dnd = Dnd { on: true, until: None, by_sharing: false };

fn timed(t: u64) -> Dnd {
    Dnd { on: true, until: Some(t), by_sharing: false }
}

fn noop(_: &mut (), _: Instant) {}

#[test]
fn a_new_object_is_off_and_holds_no_timer() {
    let d = DndApp::new();
    assert!(!d.on());
    assert_eq!(d.model(), Dnd::default());
    assert!(!d.is_armed());
}

#[test]
fn on_follows_the_model_through_a_timed_end() {
    let mut d = DndApp::new();
    assert_eq!(d.change(timed(100)), Some(Dnd::default()), "the state before, when it changed");
    assert!(d.on());
    assert_eq!(d.change(timed(100)), None, "the same state again is no change");
    let ended = d.model().expired(100, false);
    assert_eq!(d.change(ended), Some(timed(100)));
    assert!(!d.on(), "once the end is reached, on() says off with the model");
}

#[test]
fn load_sets_the_model_without_a_before() {
    let mut d = DndApp::new();
    d.set_model(UNTIMED);
    assert!(d.on());
    assert_eq!(d.model(), UNTIMED);
}

#[test]
fn the_end_timer_is_armed_only_while_a_timed_state_is_on() {
    let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
    let mut d = DndApp::new();
    d.sync_end(Some(&l.handle()), 1_000, noop);
    assert!(!d.is_armed(), "off: nothing armed");
    d.set_model(UNTIMED);
    d.sync_end(Some(&l.handle()), 1_000, noop);
    assert!(!d.is_armed(), "on with no end: nothing armed");
    d.set_model(timed(1_060));
    d.sync_end(Some(&l.handle()), 1_000, noop);
    assert!(d.is_armed(), "a timed state arms it");
    d.fired();
    assert!(!d.is_armed(), "fired: gone until synced again");
    d.sync_end(Some(&l.handle()), 1_000, noop);
    d.set_model(Dnd::default());
    d.sync_end(Some(&l.handle()), 1_000, noop);
    assert!(!d.is_armed(), "turned off: removed");
}

#[test]
fn sharing_reacts_to_edges_only() {
    let mut d = DndApp::new();
    assert_eq!(d.sharing_edge(false), None);
    assert_eq!(d.sharing_edge(true), Some(true));
    assert!(d.sharing_seen());
    assert_eq!(d.sharing_edge(true), None, "a level is no edge");
    assert_eq!(d.sharing_edge(false), Some(false));
    assert!(!d.sharing_seen());
}

#[test]
fn a_requested_do_not_disturb_end_is_refused_outside_its_bounds() {
    use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd::{For, Until};
    let duration = Err("do-not-disturb lasts 1 minute to 24 hours".to_string());
    let end = Err("the end must be within the next 24 hours".to_string());
    assert_eq!(dnd_end_unix(For(60), 1000), Ok(1060));
    assert_eq!(dnd_end_unix(For(86_400), 1000), Ok(87_400));
    assert_eq!(dnd_end_unix(For(59), 1000), duration);
    assert_eq!(dnd_end_unix(For(0), 1000), duration);
    assert_eq!(dnd_end_unix(For(86_401), 1000), duration);
    assert_eq!(dnd_end_unix(For(u32::MAX), u64::MAX - 5), duration, "refused before any addition");
    assert_eq!(dnd_end_unix(For(60), u64::MAX - 5), Ok(u64::MAX), "saturates, never overflows");
    assert_eq!(dnd_end_unix(Until(1000), 1000), end, "now is the past");
    assert_eq!(dnd_end_unix(Until(5), 1000), end, "a past end turns nothing on");
    assert_eq!(dnd_end_unix(Until(1001), 1000), Ok(1001));
    assert_eq!(dnd_end_unix(Until(1000 + 90_000), 1000), Ok(91_000));
    assert_eq!(dnd_end_unix(Until(1000 + 90_001), 1000), end);
    assert_eq!(dnd_end_unix(Until(u64::MAX), 1000), end);
}

#[test]
fn the_wait_for_an_end_is_clamped_so_it_never_overflows_an_instant() {
    assert_eq!(dnd_wait(100, 90), Duration::from_secs(10));
    assert_eq!(dnd_wait(90, 100), Duration::ZERO, "an end in the past fires now");
    assert_eq!(dnd_wait(u64::MAX, 0), Duration::from_secs(u64::from(DND_MAX_SECS) + 3_600), "a hostile file's end is clamped");
}

#[test]
fn the_log_names_the_cause_before_the_end() {
    let sharing = Dnd { on: true, until: None, by_sharing: true };
    assert_eq!(dnd_line(sharing, "screen shared", 0), "notifications: do not disturb on (screen shared)");
    assert_eq!(dnd_line(Dnd::default(), "screen sharing ended", 0), "notifications: do not disturb off (screen sharing ended)");
    assert_eq!(dnd_line(timed(600), "", 0), "notifications: do not disturb on (ends in 10 min)");
    assert_eq!(dnd_line(timed(600), "odd cause", 0), "notifications: do not disturb on (odd cause)", "a cause is never swallowed");
    assert_eq!(dnd_line(Dnd::user(true), "", 0), "notifications: do not disturb on");
}

/// A state in its own directory, so no test writes the user's saved state.
fn in_scratch(name: &str) -> DndApp {
    let dir = std::env::temp_dir().join(format!("alpheus-dnd-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    DndApp::in_dir(dir)
}

/// Runs `events` on a fresh state and compares what each answered.
fn check(name: &str, events: impl FnOnce(&mut DndApp) -> Vec<Out>, expected: Vec<Out>) {
    let mut d = in_scratch(name);
    assert_eq!(events(&mut d), expected);
    let _ = std::fs::remove_dir_all(&d.dir);
}

#[test]
fn a_user_change_answers_its_edge_once() {
    check(
        "user",
        |d| vec![d.set(true), d.set(true), d.set(false)],
        vec![Out::Changed { edge: Some(true) }, Out::Nothing, Out::Changed { edge: Some(false) }],
    );
}

#[test]
fn a_toggle_flips_the_state_and_says_which_way_it_went() {
    let mut d = in_scratch("toggle");
    assert_eq!(d.toggle(), (true, Out::Changed { edge: Some(true) }));
    assert_eq!(d.toggle(), (false, Out::Changed { edge: Some(false) }));
    let _ = std::fs::remove_dir_all(&d.dir);
}

#[test]
fn a_timed_end_by_the_clock_goes_off_and_a_calm_clock_asks_the_timer_once() {
    check(
        "clock",
        |d| {
            let first = d.apply(timed(100), "");
            vec![first, d.check_clock(false, 50), d.check_clock(false, 100)]
        },
        vec![Out::Changed { edge: Some(true) }, Out::Timer, Out::Changed { edge: Some(false) }],
    );
}

#[test]
fn sharing_does_nothing_unless_enabled() {
    check("sharing", |d| vec![d.sharing_follow(false, true), d.sharing_follow(false, false)], vec![Out::Nothing, Out::Nothing]);
}

#[test]
fn sharing_turns_it_on_and_off_with_the_capture() {
    check(
        "sharing-on",
        |d| vec![d.sharing_follow(true, true), d.sharing_follow(true, true), d.sharing_follow(true, false)],
        vec![Out::Changed { edge: Some(true) }, Out::Nothing, Out::Changed { edge: Some(false) }],
    );
}

#[test]
fn a_timer_set_on_an_already_on_state_is_a_change_without_an_edge() {
    check("no-edge", |d| vec![d.set(true), d.apply(timed(100), "")], vec![Out::Changed { edge: Some(true) }, Out::Changed { edge: None }]);
}

#[test]
fn the_muted_bell_shows_a_change_only_without_a_server_and_with_a_bell() {
    assert!(muted_bell(false, true));
    assert!(!muted_bell(true, true), "the server shows it");
    assert!(!muted_bell(false, false), "no notifications module, no bell");
}
