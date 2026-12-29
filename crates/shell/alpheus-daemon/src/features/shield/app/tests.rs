//! Tests of Shield mode's wiring (`app.rs`): nothing exists unconfigured, a notice is alpheus's own,
//! and `flag_is_watched`, `toggle_target` and `start_worker` answer as their docs say.

use super::leaf::toggle_target;
use super::out::Out;
use super::*;
use crate::features::shield::Step;
use crate::watch::watches::Watches;
use alpheus_common::exec::argv::Argv;
use alpheus_common::temp_path::TempPath;
use alpheus_shield::shield::notice_kind::NoticeKind;
use alpheus_shield::shield::run::job::Job;
use alpheus_shield::shield::state::edge::Edge;
use alpheus_shield::shield::verbs::refusals::ERR_SAME;
use alpheus_shield::shield::verbs::refusals::ERR_UNKNOWN;
use alpheus_vocab::shield::quick_out::QuickOut;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;
use alpheus_vocab::shield::shield_ask::ShieldAsk;
use alpheus_vocab::shield::shield_view::ShieldView;

#[test]
fn an_unconfigured_shield_adds_no_watch() {
    // No ShieldApp without a configured [shield]...
    assert!(ShieldApp::new(&ShieldConfig::default()).is_none());
    let partial = ShieldConfig { flag: "/var/lib/test-shield/on".into(), ..Default::default() };
    assert!(ShieldApp::new(&partial).is_none());
    // ...so watch::start passes no flag, and the instance carries no shield target.
    let theme = TempPath::dir("shield-app-theme");
    let w = Watches::start(theme.as_ref(), None).unwrap();
    assert!(!w.shield_armed());
    let c = ShieldConfig {
        flag: "/var/lib/test-shield/on".into(),
        on: Some(Argv::fixed(&["x"])),
        off: Some(Argv::fixed(&["x"])),
        ..Default::default()
    };
    assert!(ShieldApp::new(&c).is_some());
}

#[test]
fn a_shield_notice_comes_from_alpheus_at_normal_urgency() {
    use alpheus_vocab::notify::urgency::Urgency;
    let c = ShieldConfig { on_text: Some("Up".into()), ..Default::default() };
    let n = incoming(&NoticeKind::On, &c);
    assert_eq!((n.app_name.as_str(), n.summary.as_str(), n.body.as_str()), ("alpheus", "Shield on", "Up"));
    assert_eq!((n.urgency, n.expire_ms, n.replaces_id), (Urgency::Normal, -1, 0));
    assert!(n.actions.is_empty() && !n.resident && !n.transient);
    let n = incoming(&NoticeKind::Allowed("Test Stick".into()), &c);
    assert_eq!((n.summary.as_str(), n.body.as_str()), ("USB device allowed", "Test Stick"));
}

#[test]
fn a_click_on_the_row_switches_to_the_other_state_and_does_nothing_when_unknown() {
    let view = |state| Some(ShieldView { state, switching: false, failed_until: None, can_list: true, can_allow: true });
    assert_eq!(toggle_target(view(Some(true))), Some(false));
    assert_eq!(toggle_target(view(Some(false))), Some(true));
    assert_eq!(toggle_target(view(None)), None, "unknown");
    assert_eq!(toggle_target(None), None, "no view yet");
}

#[test]
fn the_panels_close_forgets_the_listing() {
    let c = ShieldConfig {
        flag: "/var/lib/test-shield/on".into(),
        on: Some(Argv::fixed(&["x"])),
        off: Some(Argv::fixed(&["x"])),
        ..Default::default()
    };
    let mut shield = ShieldApp::new(&c).unwrap();
    shield.listing = Some(Err(Reason::TimedOut));
    shield.forget_listing();
    assert!(shield.listing.is_none());
}

/// The words of what a transition answered, in the order the root runs them.
fn kinds(out: Out) -> Vec<&'static str> {
    out.steps()
        .map(|step| match step {
            Step::Spawn(Job::List, ..) => "spawn list",
            Step::Spawn(..) => "spawn",
            Step::Quick(QuickOut::Listed(_)) => "quick listed",
            Step::Quick(QuickOut::AllowDone { .. }) => "quick allow done",
            Step::Quick(QuickOut::AllowRefused(_)) => "quick allow refused",
            Step::AutoRefused => "auto refused",
            Step::Notice(NoticeKind::On) => "notice on",
            Step::Notice(NoticeKind::Off) => "notice off",
            Step::Notice(_) => "notice",
            Step::Hooks(true) => "hooks on",
            Step::Hooks(false) => "hooks off",
            Step::Publish => "publish",
            Step::Timer => "timer",
            Step::Auto(_) => "auto",
            Step::Picker { .. } => "picker",
        })
        .collect()
}

/// A configured Shield over a flag file in its own directory; `on` is the flag's first state.
fn shield_with(name: &str, on: bool, blocked: bool) -> (ShieldApp, TempPath) {
    let dir = TempPath::dir(name);
    let flag = dir.as_ref().join("flag");
    if on {
        std::fs::write(&flag, "").unwrap();
    }
    let blocked = blocked.then(|| Argv::fixed(&["usbguard"]));
    let c = ShieldConfig {
        flag: flag.to_string_lossy().into_owned(),
        on: Some(Argv::fixed(&["x"])),
        off: Some(Argv::fixed(&["x"])),
        blocked,
        ..Default::default()
    };
    (ShieldApp::new(&c).unwrap(), dir)
}

#[test]
fn a_flag_edge_answers_the_notice_the_hooks_and_the_follow_ups_in_order() {
    let (mut sh, dir) = shield_with("shield-leaf-edge", true, false);
    assert_eq!(kinds(sh.start()), ["publish", "auto"]);
    std::fs::remove_file(dir.as_ref().join("flag")).unwrap();
    let (edge, outs) = sh.readable(false, Instant::now());
    assert_eq!(edge, Some(Edge::Off));
    assert_eq!(kinds(outs), ["notice off", "hooks off", "publish", "timer", "auto"]);
    let (edge, outs) = sh.readable(false, Instant::now());
    assert_eq!(edge, None, "no change, no edge");
    assert_eq!(kinds(outs), ["publish", "timer", "auto"]);
}

#[test]
fn a_switch_needs_a_known_state_and_spawns_one_worker() {
    let (mut sh, _dir) = shield_with("shield-leaf-switch", true, false);
    assert_eq!(sh.switch(false).err(), Some(ERR_UNKNOWN), "the flag was not read yet");
    let _ = sh.start();
    assert_eq!(sh.switch(true).err(), Some(ERR_SAME), "already on");
    assert_eq!(kinds(sh.switch(false).unwrap()), ["spawn", "publish", "timer"]);
    assert_eq!(sh.switch(false).err(), Some(ERR_BUSY), "one at a time");
}

#[test]
fn a_read_of_the_blocked_devices_is_one_worker_whoever_asks() {
    let (mut sh, _dir) = shield_with("shield-leaf-list", true, false);
    assert!(sh.list(ListFor::Detail).asks_nothing(), "no command to read them");
    let (mut sh, _dir) = shield_with("shield-leaf-list2", true, true);
    assert_eq!(kinds(sh.list(ListFor::Detail)), ["spawn list"]);
    assert!(sh.list(ListFor::Verb).asks_nothing(), "the second asker joins the read in flight");
}

#[test]
fn a_refused_allow_from_the_panel_clears_its_tag_only() {
    let (mut sh, _dir) = shield_with("shield-leaf-ask", true, true);
    let outs = sh.ask(ShieldAsk::Allow(7), None, Instant::now());
    assert_eq!(kinds(outs), ["quick allow refused"], "no allow command configured");
    assert!(sh.ask(ShieldAsk::Toggle, None, Instant::now()).asks_nothing(), "no view: the row does nothing");
}

#[test]
fn a_panel_that_waits_for_nothing_reads_nothing_and_a_fresh_view_is_published() {
    let (mut sh, _dir) = shield_with("shield-leaf-panel", true, true);
    assert!(sh.panel_wants_read(false).asks_nothing());
    assert_eq!(kinds(sh.panel_wants_read(true)), ["spawn list"]);
    assert_eq!(kinds(sh.before_panel(true, false, Instant::now())), ["publish"]);
    assert_eq!(kinds(sh.failed_due(Instant::now())), ["publish"]);
}

#[test]
fn an_answer_that_asks_a_step_twice_asks_it_once_in_the_fixed_order() {
    let answer = Out::followed(Some(Edge::On)).then(Out::noticed(NoticeKind::On)).then(Out::followed(None)).then(Out::tracked());
    assert_eq!(kinds(answer), ["notice on", "publish", "timer", "auto"], "one publish, one timer, one auto");
    assert_eq!(
        kinds(Out::tracked().then(Out::noticed(NoticeKind::Off))),
        ["notice off", "publish", "timer"],
        "a later answer does not unask the view"
    );
    let edge = |out: Out| out.steps().find_map(|s| if let Step::Auto(e) = s { Some(e) } else { None });
    assert_eq!(edge(Out::followed(Some(Edge::Off)).then(Out::followed(None))), Some(Some(Edge::Off)), "a later 'no edge' keeps the edge");
    assert_eq!(edge(Out::followed(None).then(Out::followed(Some(Edge::On)))), Some(Some(Edge::On)), "a later edge replaces 'no edge'");
}

#[test]
fn a_flag_edge_after_a_failed_switch_tells_the_refusal_before_the_edge() {
    let answer = Out::followed(Some(Edge::Off)).then(Out::refused_switch());
    assert_eq!(kinds(answer), ["auto refused", "notice", "publish", "timer", "auto"]);
}

#[test]
fn the_steps_of_one_answer_come_in_the_order_the_root_runs_them() {
    let answer = Out::followed(Some(Edge::On))
        .then(Out::with_quick(QuickOut::AllowRefused(3)))
        .then(Out::spawned(Job::List, 0, Argv::fixed(&["x"])))
        .hooking(Some(Edge::On));
    assert_eq!(kinds(answer), ["spawn list", "quick allow refused", "hooks on", "publish", "timer", "auto"]);
}
