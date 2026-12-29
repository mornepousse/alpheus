//! Tests of the displays' wiring: the DRM directory, `displays.toml` reading, the verbs against a
//! controller with a fake sender, and the waiting client. No Wayland and no real `/sys`.

use crate::features::displays::actions::execute;
use crate::features::displays::app::{Out, TryClient, taken, try_reply, unavailable, verb, verb_guarded};
use crate::features::displays::links::{DisplayLinks, is_displaylink};
use crate::features::displays::profiles_file::{InvalidFile, read_profiles, read_profiles_with};
use crate::shell::socket::pending::Pending;
use alpheus_common::displays::wire::Snapshot;
use alpheus_common::displays::wire::status::Status;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::temp_path::TempPath;
use alpheus_displays::control::action::DisplayAction;
use alpheus_displays::control::controller::Controller;
use alpheus_displays::control::event::Event;
use alpheus_displays::model::head::Head;
use alpheus_displays::model::target::Target;
use std::io::Read;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::time::Instant;

/// A sysfs-shaped tree: the connector's `device` links to its card, whose `device/driver`
/// names the driver.
fn add_drm_card(drm: &Path, card: &str, driver: &str, connectors: &[&str]) {
    std::fs::create_dir_all(drm.join(card).join("device")).unwrap();
    symlink(format!("../../../bus/pci/drivers/{driver}"), drm.join(card).join("device/driver")).unwrap();
    for c in connectors {
        std::fs::create_dir_all(drm.join(format!("{card}-{c}"))).unwrap();
        symlink(format!("../{card}"), drm.join(format!("{card}-{c}/device"))).unwrap();
    }
}

#[test]
fn displaylink_detection_reads_the_driver_link() {
    let drm = TempPath::dir("drm-displaylink");
    add_drm_card(&drm, "card0", "i915", &["eDP-1", "DVI-I-10", "HDMI-A-1"]);
    add_drm_card(&drm, "card2", "evdi", &["DVI-I-1", "HDMI-A-11"]);
    // A DisplayLink connector can carry the driver link itself, under the connector.
    std::fs::create_dir_all(drm.join("card3-DP-5/device")).unwrap();
    symlink("../../../../bus/platform/drivers/evdi", drm.join("card3-DP-5/device/driver")).unwrap();
    assert!(is_displaylink(&drm, "DVI-I-1"), "a connector of the evdi card");
    assert!(is_displaylink(&drm, "DP-5"), "a driver link right under the connector");
    assert!(!is_displaylink(&drm, "eDP-1"), "i915");
    assert!(!is_displaylink(&drm, "DVI-I-10"), "the whole name, not a prefix of another");
    assert!(!is_displaylink(&drm, "HDMI-A-1"), "not the evdi card's HDMI-A-11");
    assert!(!is_displaylink(&drm, "HEADLESS-1"), "no connector");
    assert!(!is_displaylink(&drm, "../card2"), "never a path");
    assert!(!is_displaylink(&drm.join("missing"), "DVI-I-1"), "no directory: not DisplayLink");
}

#[test]
fn a_driver_name_must_end_in_evdi_and_an_unreadable_name_is_not_displaylink() {
    use std::os::unix::ffi::OsStrExt;
    let drm = TempPath::dir("drm-driver-names");
    add_drm_card(&drm, "card1", "nvidia-evdi", &["DP-7"]);
    add_drm_card(&drm, "card2", "evdi-extra", &["DP-8"]);
    add_drm_card(&drm, "card3", "i915", &["eDP-1"]);
    // A directory whose name is not UTF-8 is skipped, never taken for a match.
    std::fs::create_dir(drm.join(std::ffi::OsStr::from_bytes(b"card4-DP-9\xff"))).unwrap();
    assert!(is_displaylink(&drm, "DP-7"), "a driver name ending in evdi");
    assert!(!is_displaylink(&drm, "DP-8"), "a driver name that only starts with evdi");
    assert!(!is_displaylink(&drm, "eDP-1"), "another screen is not claimed by the unreadable entry");
}

/// An enabled head called `name`, with nothing else filled in.
fn a_head(name: &str) -> Head {
    Head {
        name: name.into(),
        description: String::new(),
        make: String::new(),
        model: String::new(),
        serial: String::new(),
        enabled: true,
        modes: Vec::new(),
        current: None,
        x: 0,
        y: 0,
        scale: 1.0,
        transform: 0,
        displaylink: false,
    }
}

const PROFILE: &str = r#"
[[profile]]
name = "Desk"
[[profile.display]]
description = "Alpha P24 A1"
mode = "1920x1080@60"
placement = { x = 0, y = 0 }
"#;

#[test]
fn displays_toml_is_read_whole_to_the_config_cap_from_a_regular_file_only() {
    let dir = TempPath::dir("displays-toml");
    let path = dir.join("displays.toml");
    assert_eq!(read_profiles(&path), (Vec::new(), None), "absent: no profile, nothing wrong");
    std::fs::write(&path, PROFILE).unwrap();
    let (profiles, invalid) = read_profiles(&path);
    assert_eq!((profiles.len(), invalid), (1, None));
    std::fs::write(&path, "[[profile").unwrap();
    assert!(matches!(read_profiles(&path), (p, Some(_)) if p.is_empty()), "invalid");
    // The whole file up to the config cap (1 MiB), as the control center reads it; past it, refused.
    std::fs::write(&path, format!("#{}\n{PROFILE}", "a".repeat(70 * 1024))).unwrap();
    assert_eq!(read_profiles(&path).0.len(), 1, "a profile past 64 KiB is read");
    std::fs::write(&path, format!("{PROFILE}#{}\n", "a".repeat(1 << 20))).unwrap();
    assert!(matches!(read_profiles(&path), (p, Some(_)) if p.is_empty()), "over 1 MiB: refused, never a part");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(matches!(read_profiles(&path), (p, Some(_)) if p.is_empty()), "a directory");
    std::fs::remove_dir(&path).unwrap();
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: `c` is a NUL-terminated path that outlives the call.
    let made = unsafe { libc::mkfifo(c.as_ptr(), 0o600) };
    assert_eq!(made, 0);
    assert!(matches!(read_profiles(&path), (p, Some(_)) if p.is_empty()), "a FIFO, without blocking");
}

#[test]
fn an_invalid_displays_toml_is_logged_once_per_change() {
    let mut seen = InvalidFile::default();
    assert!(!seen.note(None));
    assert!(seen.note(Some(1)));
    assert!(!seen.note(Some(1)), "the same file at the next debounce");
    assert!(seen.note(Some(2)), "changed, still invalid");
    assert!(!seen.note(None));
    assert!(seen.note(Some(2)), "fixed, then broken again");
}

#[test]
fn displaylink_is_read_once_per_new_head_name() {
    let mut links = DisplayLinks::default();
    let mut reads: Vec<String> = Vec::new();
    let mut read = |n: &str| {
        reads.push(n.to_string());
        n.starts_with("DVI")
    };
    let mut heads = vec![a_head("eDP-1"), a_head("DVI-I-1")];
    links.mark(&mut heads, &mut read);
    assert_eq!((heads[0].displaylink, heads[1].displaylink), (false, true));
    let mut again = vec![a_head("eDP-1"), a_head("DVI-I-1")];
    links.mark(&mut again, &mut read);
    assert!(again[1].displaylink, "kept from the first read");
    links.mark(&mut [a_head("eDP-1")], &mut read);
    let mut back = vec![a_head("eDP-1"), a_head("DVI-I-1")];
    links.mark(&mut back, &mut read);
    assert!(back[1].displaylink);
    assert_eq!(reads, ["eDP-1", "DVI-I-1", "DVI-I-1"], "a head that left and came back is new");
}

use alpheus_common::displays::active::Active;
use alpheus_common::displays::mode::Mode;
use alpheus_common::displays::scale::Scale;
use alpheus_common::displays::step::Step;
use alpheus_common::displays::wire::trial_end::TrialEnd;
use alpheus_common::displays::wire::trial_state::TrialState;
use alpheus_common::displays::wire::{decode_snapshot, encode_desired};
use alpheus_common::launcher_ipc::decode::decode_reply;
use alpheus_displays::control::controller::WATCHDOG;
use alpheus_displays::model::head_mode::HeadMode;
use std::time::Duration;

/// An enabled 1920x1080 60 Hz head at `x`.
fn a_head_with_a_mode(name: &str, x: i32) -> Head {
    let mut h = a_head(name);
    h.make = format!("Make {name}");
    h.modes = vec![HeadMode { width: 1920, height: 1080, mhz: 60_000, preferred: true }];
    h.current = Some(0);
    h.x = x;
    h
}

/// A controller that read two screens side by side.
fn a_controller_with_two_screens(now: Instant) -> Controller {
    let mut c = Controller::new(false);
    c.on_event(Event::Done(vec![a_head_with_a_mode("DP-1", 0), a_head_with_a_mode("DP-2", 1920)]), now);
    c
}

/// The body of an `outputs-try` that puts `output` at `x` with a scale of 2.
fn scale_two(output: &str, x: i32) -> String {
    let mode = Mode { width: 1920, height: 1080, refresh: 60 };
    encode_desired(&[Step { output: output.into(), active: Some(Active { mode, x, y: 0, scale: Scale(2000), transform: 0 }) }])
}

/// Every configuration sent, its generation and targets.
#[derive(Default)]
struct Sent(Vec<(u64, Vec<Target>)>);

impl Sent {
    /// A sender that records every configuration and says it was built.
    fn ok(&mut self) -> impl FnMut(u64, &[Target]) -> bool + '_ {
        |g, t| {
            self.0.push((g, t.to_vec()));
            true
        }
    }
}

/// The snapshot a reply carries; any other reply fails the test.
fn snapshot_of(reply: Option<Reply>) -> Snapshot {
    match reply {
        Some(Reply::Outputs(body)) => decode_snapshot(&body).unwrap(),
        other => panic!("not a snapshot: {other:?}"),
    }
}

#[test]
fn executing_actions_collects_the_profiles_the_compositor_accepted() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    let mut applied = Vec::new();
    let actions = vec![DisplayAction::ProfileApplied("Desk-Test".into()), DisplayAction::Log("displays: x")];
    assert_eq!(execute(&mut c, actions, now, &mut sent.ok(), &mut applied), None, "no answer for it");
    assert_eq!(applied, ["Desk-Test"]);
    assert!(sent.0.is_empty());
}

#[test]
fn an_unavailable_verb_says_whether_displays_is_off_or_the_compositor_has_no_manager() {
    assert_eq!(unavailable(false), Reply::Error("displays are off in bar.toml".into()));
    assert_eq!(unavailable(true), Reply::Error("the compositor has no output management".into()));
}

#[test]
fn the_outputs_verb_answers_from_memory() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    let s = snapshot_of(verb(&mut c, &Request::Outputs, now, &mut sent.ok(), &mut Vec::new()));
    assert_eq!(s.status, Status::Ready);
    assert_eq!(
        s.outputs.iter().map(|o| (o.name.as_str(), o.active.as_ref().map(|a| a.x))).collect::<Vec<_>>(),
        [("DP-1", Some(0)), ("DP-2", Some(1920))]
    );
    assert_eq!(s.trial, TrialState::None);
    assert!(sent.0.is_empty(), "no compositor round trip");
}

#[test]
fn a_try_waits_for_the_compositor_and_its_answer_opens_the_trial() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    assert_eq!(
        verb(&mut c, &Request::OutputsTry(scale_two("DP-1", 0)), now, &mut sent.ok(), &mut Vec::new()),
        None,
        "pending until the answer"
    );
    assert_eq!(sent.0.len(), 1, "one configuration sent");
    let (generation, targets) = sent.0[0].clone();
    assert_eq!(targets[0].state.map(|s| s.3), Some(2.0));
    let answer = c.on_event(Event::Succeeded(generation), now);
    assert_eq!(execute(&mut c, answer, now, &mut sent.ok(), &mut Vec::new()), Some(Ok(())));
    let s = snapshot_of(verb(&mut c, &Request::Outputs, now + Duration::from_secs(3), &mut sent.ok(), &mut Vec::new()));
    assert_eq!(s.trial, TrialState::Open { seconds_left: 12 });
}

#[test]
fn a_refused_try_is_answered_with_its_reason() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    let answer = verb(&mut c, &Request::OutputsTry(scale_two("DP-1", 0)), now, &mut sent.ok(), &mut Vec::new());
    assert_eq!(answer, None);
    let refused = c.on_event(Event::Failed(sent.0[0].0), now);
    assert_eq!(
        execute(&mut c, refused, now, &mut sent.ok(), &mut Vec::new()).map(try_reply),
        Some(Reply::Error("the compositor refused this configuration".into()))
    );
}

#[test]
fn a_try_refused_before_the_compositor_is_answered_at_once() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    let ask =
        |c: &mut Controller, body: &str, sent: &mut Sent| verb(c, &Request::OutputsTry(body.into()), now, &mut sent.ok(), &mut Vec::new());
    assert_eq!(ask(&mut c, &scale_two("HDMI-A-9", 0), &mut sent), Some(Reply::Error("the compositor refused this configuration".into())));
    assert_eq!(ask(&mut c, "step\tDP-1\toff\nstep\tDP-2\toff\n", &mut sent), Some(Reply::Error("refused: no screen would stay on".into())));
    assert!(matches!(ask(&mut c, "nonsense", &mut sent), Some(Reply::Error(e)) if e.starts_with("malformed request: ")));
    assert_eq!(ask(&mut c, "", &mut sent), Some(Reply::Done), "nothing to try");
    assert!(sent.0.is_empty());
    assert_eq!(ask(&mut c, &scale_two("DP-1", 0), &mut sent), None);
    assert_eq!(ask(&mut c, &scale_two("DP-2", 1920), &mut sent), Some(Reply::Error("another change is in progress".into())));
    assert_eq!(sent.0.len(), 1);
}

#[test]
fn a_try_that_cannot_be_built_is_answered_at_once() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let answer = verb(&mut c, &Request::OutputsTry(scale_two("DP-1", 0)), now, &mut |_, _| false, &mut Vec::new());
    assert!(matches!(answer, Some(Reply::Error(_))), "{answer:?}");
    assert_eq!(c.in_flight(), None, "nothing waits for an answer");
}

/// The client waits 7 s for a try; the watchdog answers it after 5 s at most.
#[test]
fn an_unanswered_try_is_answered_by_the_watchdog_before_the_client_gives_up() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    assert_eq!(verb(&mut c, &Request::OutputsTry(scale_two("DP-1", 0)), now, &mut sent.ok(), &mut Vec::new()), None);
    let at = c.next_deadline().expect("the watchdog");
    assert!(at <= now + WATCHDOG && WATCHDOG < alpheus_common::launcher_ipc::limits::OUTPUTS_TRY_TIMEOUT);
    let late = c.tick(&Vec::new, at);
    assert_eq!(execute(&mut c, late, at, &mut sent.ok(), &mut Vec::new()), Some(Ok(())), "possibly applied: done");
}

#[test]
fn keep_and_revert_answer_done() {
    for (request, end, sends) in [(Request::OutputsKeep, TrialEnd::Kept, 0), (Request::OutputsRevert, TrialEnd::Reverted, 1)] {
        let now = Instant::now();
        let mut c = a_controller_with_two_screens(now);
        let mut sent = Sent::default();
        verb(&mut c, &Request::OutputsTry(scale_two("DP-1", 0)), now, &mut sent.ok(), &mut Vec::new());
        let answer = c.on_event(Event::Succeeded(sent.0[0].0), now);
        execute(&mut c, answer, now, &mut sent.ok(), &mut Vec::new());
        // The compositor's `done` after the answer: DP-1 at scale 2.
        let mut applied = a_head_with_a_mode("DP-1", 0);
        applied.scale = 2.0;
        assert!(c.on_event(Event::Done(vec![applied, a_head_with_a_mode("DP-2", 1920)]), now).is_empty());
        assert_eq!(verb(&mut c, &request, now, &mut sent.ok(), &mut Vec::new()), Some(Reply::Done), "{request:?}");
        assert_eq!(sent.0.len(), 1 + sends, "{request:?}: the state from before sent back, or nothing");
        if sends == 1 {
            // The end is reported once the compositor showed the state from before.
            assert_eq!(snapshot_of(verb(&mut c, &Request::Outputs, now, &mut sent.ok(), &mut Vec::new())).trial, TrialState::Busy);
            let answer = c.on_event(Event::Succeeded(sent.0[1].0), now);
            execute(&mut c, answer, now, &mut sent.ok(), &mut Vec::new());
            c.on_event(Event::Done(vec![a_head_with_a_mode("DP-1", 0), a_head_with_a_mode("DP-2", 1920)]), now);
        }
        assert_eq!(snapshot_of(verb(&mut c, &Request::Outputs, now, &mut sent.ok(), &mut Vec::new())).trial, TrialState::Ended(end));
    }
    // No trial now, but one was seen (a revert racing the daemon's own deadline): nothing to do.
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    verb(&mut c, &Request::OutputsTry(scale_two("DP-1", 0)), now, &mut sent.ok(), &mut Vec::new());
    let refused = c.on_event(Event::Failed(sent.0[0].0), now);
    execute(&mut c, refused, now, &mut sent.ok(), &mut Vec::new());
    assert_eq!(verb(&mut c, &Request::OutputsKeep, now, &mut sent.ok(), &mut Vec::new()), Some(Reply::Done), "no trial: nothing to do");
    assert_eq!(verb(&mut c, &Request::OutputsRevert, now, &mut sent.ok(), &mut Vec::new()), Some(Reply::Done));
    assert_eq!(sent.0.len(), 1, "nothing sent but the try");
}

/// A keep or a revert reaching a daemon that never took a try (it
/// restarted mid-trial) says so, rather than a done the TUI would read as rolled back.
#[test]
fn keep_and_revert_without_any_trial_say_the_daemon_restarted() {
    let now = Instant::now();
    let mut c = a_controller_with_two_screens(now);
    let mut sent = Sent::default();
    for request in [Request::OutputsKeep, Request::OutputsRevert] {
        assert_eq!(
            verb(&mut c, &request, now, &mut sent.ok(), &mut Vec::new()),
            Some(Reply::Error("no trial in progress (the daemon restarted)".into())),
            "{request:?}"
        );
    }
    assert!(sent.0.is_empty());
}

/// A displays.toml past 8 KiB hands the parse's peak back to the system; a small one does not.
#[test]
fn a_large_displays_toml_releases_its_parse_memory() {
    let dir = TempPath::dir("displays-toml-release");
    let path = dir.join("displays.toml");
    let mut released = 0;
    std::fs::write(&path, PROFILE).unwrap();
    assert_eq!(read_profiles_with(&path, &mut || released += 1).0.len(), 1);
    assert_eq!(released, 0, "small");
    std::fs::write(&path, format!("#{}\n{PROFILE}", "a".repeat(8 * 1024))).unwrap();
    assert_eq!(read_profiles_with(&path, &mut || released += 1).0.len(), 1);
    assert_eq!(released, 1, "past 8 KiB");
    std::fs::write(&path, format!("#{}\n[[profile", "a".repeat(8 * 1024))).unwrap();
    assert!(read_profiles_with(&path, &mut || released += 1).1.is_some());
    assert_eq!(released, 2, "parsed, even when invalid");
}

#[test]
fn a_waiting_client_gets_the_answer_once() {
    let mut client = TryClient::default();
    let (pending, mut peer) = Pending::pair();
    client.wait(pending, None);
    assert!(client.waiting() && !client.check(), "still there");
    assert!(client.answer(Reply::Error("the compositor refused this configuration".into())));
    let mut bytes = Vec::new();
    peer.read_to_end(&mut bytes).unwrap();
    assert_eq!(decode_reply(&bytes).unwrap(), Reply::Error("the compositor refused this configuration".into()));
    assert!(!client.waiting());
    assert!(!client.answer(Reply::Done), "answered once");
}

#[test]
fn a_second_waiting_client_answers_the_first_as_busy() {
    let mut client = TryClient::default();
    let (first, mut first_peer) = Pending::pair();
    let (second, mut second_peer) = Pending::pair();
    client.wait(first, None);
    client.wait(second, None);
    let mut bytes = Vec::new();
    first_peer.read_to_end(&mut bytes).unwrap();
    assert_eq!(decode_reply(&bytes).unwrap(), Reply::Error("another change is in progress".into()));
    assert!(client.waiting(), "the newer one waits");
    assert!(client.answer(Reply::Done));
    let mut bytes = Vec::new();
    second_peer.read_to_end(&mut bytes).unwrap();
    assert_eq!(decode_reply(&bytes).unwrap(), Reply::Done);
}

#[test]
fn a_panicking_verb_answers_internal_error() {
    assert_eq!(verb_guarded(|| panic!("boom")), Some(Reply::Error("internal error".into())));
    assert_eq!(verb_guarded(|| Some(Reply::Done)), Some(Reply::Done));
    assert_eq!(verb_guarded(|| None), None, "a try kept for the compositor stays kept");
}

#[test]
fn a_client_that_hung_up_mid_try_is_dropped_unanswered() {
    let mut client = TryClient::default();
    let (pending, peer) = Pending::pair();
    client.wait(pending, None);
    drop(peer);
    assert!(client.check(), "nobody waits any more");
    assert!(!client.waiting(), "its connection is closed, not kept until the answer");
    assert!(!client.answer(Reply::Done), "the late answer goes nowhere");
}

/// Pushes each name as `execute` does, hands them over, and compares what the root hears.
fn check(names: &[&str], expected: &[Out]) {
    let mut applied: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let first = taken(&mut applied);
    let second = taken(&mut applied);
    assert_eq!([first, second], expected);
}

#[test]
fn accepted_profiles_are_handed_over_once() {
    check(&["desk"], &[Out::Applied(vec!["desk".into()]), Out::Nothing]);
    check(&[], &[Out::Nothing, Out::Nothing]);
}
