//! The resident `alpheus-polkit` against a PRIVATE dbus-daemon started by the test, with a fake
//! polkitd (`support/polkit.rs`) and fake prompts (`/bin/sh` scripts in the test's own directory):
//! never the system bus, never a real polkitd, helper or password.
//! `nix develop -c cargo test -p alpheus-daemon --test polkit_private_bus -- --ignored`

mod common;

use alpheus_common::polkit_request::{decode::decode, identity::Identity};
use common::polkit::{AGENT_IFACE, AGENT_PATH, FakeAuthority, fake_prompt, fake_script, start_agent};
use common::{GroupChild, Peer, PrivateBus, TempDir, process_alive, wait_for_pid_file};
use dbus::Message;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(5);
const CANCELLED: &str = "org.freedesktop.PolicyKit1.Error.Cancelled";
const USER: &[(&str, &str, u32)] = &[("unix-user", "uid", 1000)];

/// A bus, a fake polkitd, a prompt script and the agent registered with it.
struct Rig {
    // Declared so the agent goes first, then polkitd, then the bus.
    agent: GroupChild,
    authority: FakeAuthority,
    name: String,
    _dir: TempDir,
    bus: PrivateBus,
}

fn rig(test: &str, body: &str) -> Rig {
    let bus = PrivateBus::start(test);
    let dir = TempDir::new(&format!("alpheus-polkit-{test}"));
    let authority = FakeAuthority::start(&bus, false);
    let prompt = fake_prompt(&dir.0, body);
    let agent = start_agent(&bus, &prompt, true);
    let name = authority.registered(WITHIN).expect("the agent registers");
    Rig { agent, authority, name, _dir: dir, bus }
}

fn reply(rx: &Receiver<Result<(), String>>) -> Result<(), String> {
    rx.recv_timeout(WITHIN).expect("polkitd gets one reply")
}

fn exit_of(agent: &mut GroupChild, within: Duration) -> Option<ExitStatus> {
    let end = Instant::now() + within;
    loop {
        if let Some(status) = agent.try_wait().unwrap() {
            return Some(status);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn lines(path: &Path) -> usize {
    fs::read_to_string(path).map_or(0, |t| t.lines().count())
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn registers_on_the_session_with_its_path() {
    let r = rig("registers", "exit 0");
    assert_eq!(r.authority.registration(), Some(("c1".to_string(), AGENT_PATH.to_string())));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn an_authenticated_prompt_answers_polkit() {
    let r = rig("authenticated", "exit 0");
    assert_eq!(reply(&r.authority.begin(&r.name, "cookie-1", USER)), Ok(()));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_cancelled_prompt_answers_cancelled() {
    let r = rig("cancelled", "exit 1");
    assert_eq!(reply(&r.authority.begin(&r.name, "cookie-1", USER)), Err(CANCELLED.to_string()));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_crashed_prompt_answers_cancelled_and_the_agent_stays() {
    let dir = TempDir::new("alpheus-polkit-crashed-count");
    let count = dir.0.join("count");
    let body =
        format!("n=$(cat '{0}' 2>/dev/null || echo 0)\necho $((n + 1)) > '{0}'\n[ \"$n\" = 0 ] && kill -9 $$\nexit 0", count.display());
    let r = rig("crashed", &body);
    assert_eq!(reply(&r.authority.begin(&r.name, "cookie-1", USER)), Err(CANCELLED.to_string()));
    assert_eq!(reply(&r.authority.begin(&r.name, "cookie-2", USER)), Ok(()));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn cancel_authentication_stops_the_prompt() {
    let dir = TempDir::new("alpheus-polkit-cancel-pid");
    let pid_file = dir.0.join("pid");
    let r = rig("cancel", &format!("echo $$ > '{}'\nexec sleep 30", pid_file.display()));
    let rx = r.authority.begin(&r.name, "cookie-1", USER);
    let pid = wait_for_pid_file(&pid_file, WITHIN);
    r.authority.cancel(&r.name, "cookie-1");
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).expect("a reply within 2 s"), Err(CANCELLED.to_string()));
    assert!(!process_alive(pid), "the prompt is gone once polkit has its reply");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_second_request_waits_for_the_first() {
    let dir = TempDir::new("alpheus-polkit-waits-files");
    let (runs, go) = (dir.0.join("runs"), dir.0.join("go"));
    let body = format!("echo run >> '{0}'\nwhile [ ! -f '{1}' ]; do sleep 0.05; done\nexit 0", runs.display(), go.display());
    let r = rig("waits", &body);
    let first = r.authority.begin(&r.name, "cookie-1", USER);
    let second = r.authority.begin(&r.name, "cookie-2", USER);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(lines(&runs), 1, "one prompt at a time");
    assert!(first.try_recv().is_err() && second.try_recv().is_err(), "both replies are held");
    fs::write(&go, "").unwrap();
    assert_eq!(reply(&first), Ok(()));
    assert_eq!(reply(&second), Ok(()));
    assert_eq!(lines(&runs), 2);
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_second_request_sent_as_the_first_prompt_exits_still_starts() {
    // A back-to-back sweep: the prompt lives about 100 ms and the second request is sent from 90 ms to
    // 110 ms after the first, 1 ms further each round, around the first prompt's end. It fails when the
    // loop's drain is removed entirely; it does not pin the microsecond window of a flush reading a
    // request into libdbus's queue (narrowing the drain to the bus fd's wake-ups stays green).
    let r = rig("race", "sleep 0.1\nexit 0");
    for i in 0..20u64 {
        let first = r.authority.begin(&r.name, &format!("first-{i}"), USER);
        std::thread::sleep(Duration::from_millis(90 + i));
        let second = r.authority.begin(&r.name, &format!("second-{i}"), USER);
        assert_eq!(reply(&first), Ok(()), "round {i}");
        assert_eq!(reply(&second), Ok(()), "round {i}");
    }
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn the_request_reaches_the_prompt_on_stdin() {
    let dir = TempDir::new("alpheus-polkit-stdin-file");
    let out = dir.0.join("stdin.bin");
    let r = rig("stdin", &format!("cat > '{}'\nexit 0", out.display()));
    let rx = r.authority.begin_message(
        &r.name,
        "cookie-xyz",
        "Install a fictional package",
        &[("unix-user", "uid", 1000), ("unix-group", "gid", 10)],
    );
    assert_eq!(reply(&rx), Ok(()));
    let request = decode(&fs::read(&out).unwrap()).expect("a well-formed request");
    assert_eq!(request.cookie, "cookie-xyz");
    assert_eq!(request.message, "Install a fictional package");
    assert_eq!(request.identities, vec![Identity::User(1000), Identity::Group(10)]);
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_refused_registration_exits_3() {
    let bus = PrivateBus::start("refused");
    let dir = TempDir::new("alpheus-polkit-refused");
    let authority = FakeAuthority::start(&bus, true);
    let mut agent = start_agent(&bus, &fake_prompt(&dir.0, "exit 0"), true);
    let status = exit_of(&mut agent, WITHIN).expect("the agent exits");
    assert_eq!(status.code(), Some(3));
    assert_eq!(authority.registered(Duration::from_millis(100)), None);
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_foreign_caller_is_denied() {
    let dir = TempDir::new("alpheus-polkit-foreign-runs");
    let runs = dir.0.join("runs");
    let r = rig("foreign", &format!("echo run >> '{}'\nexit 0", runs.display()));
    let stranger = Peer::connect(&r.bus);
    for member in ["BeginAuthentication", "CancelAuthentication"] {
        let call = Message::new_method_call(r.name.as_str(), AGENT_PATH, AGENT_IFACE, member).unwrap().append1("cookie-1");
        let error = stranger.call(call).expect_err("not polkit");
        assert_eq!(error.name(), Some("org.freedesktop.DBus.Error.AccessDenied"), "{member}");
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(lines(&runs), 0, "a denied call starts no prompt");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn sigterm_unregisters_and_exits_0() {
    let mut r = rig("sigterm", "exit 0");
    // SAFETY: SIGTERM to the pid of the agent this test started and has not reaped.
    unsafe { libc::kill(r.agent.id() as i32, libc::SIGTERM) };
    assert_eq!(exit_of(&mut r.agent, WITHIN).expect("the agent exits").code(), Some(0));
    assert!(r.authority.unregistered(WITHIN), "the agent unregistered before leaving");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn sigterm_with_a_prompt_that_ignores_it_still_exits_within_a_bound() {
    let dir = TempDir::new("alpheus-polkit-stubborn-pid");
    let pid_file = dir.0.join("pid");
    let mut r = rig("stubborn", &format!("trap '' TERM\necho $$ > '{}'\nexec sleep 30", pid_file.display()));
    let rx = r.authority.begin(&r.name, "cookie-1", USER);
    let pid = wait_for_pid_file(&pid_file, WITHIN);
    // SAFETY: SIGTERM to the pid of the agent this test started and has not reaped.
    unsafe { libc::kill(r.agent.id() as i32, libc::SIGTERM) };
    let status = exit_of(&mut r.agent, Duration::from_secs(3)).expect("the agent does not wait for the prompt");
    assert_eq!(status.code(), Some(0), "{:?}", status.signal());
    assert_eq!(reply(&rx), Err(CANCELLED.to_string()));
    assert!(!process_alive(pid), "the prompt was killed, not orphaned");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn polkit_owner_change_exits_1() {
    let mut r = rig("owner", "exit 0");
    r.authority.release_name();
    assert_eq!(exit_of(&mut r.agent, WITHIN).expect("the agent exits").code(), Some(1));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn the_agent_starts_polkitd_when_it_is_not_running() {
    // A real activation: polkit's name is declared in the private bus's service directory, its
    // Exec touches a marker, and the fake takes the name only once the marker exists. Nothing
    // else starts it, so the agent registers only if it asked the bus to activate polkitd.
    let bus = PrivateBus::start("activation");
    let dir = TempDir::new("alpheus-polkit-activation");
    let marker = dir.0.join("activated");
    bus.add_service("org.freedesktop.PolicyKit1", &fake_script(&dir.0, "polkitd", &format!("touch '{}'\nexec sleep 30", marker.display())));
    let authority = FakeAuthority::start_when(&bus, &marker);
    let mut agent = start_agent(&bus, &fake_prompt(&dir.0, "exit 0"), true);
    assert!(authority.registered(WITHIN).is_some(), "the agent registers with the activated polkitd");
    assert_eq!(exit_of(&mut agent, Duration::from_millis(300)), None, "the activation's NameOwnerChanged is not a restart");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn no_wayland_exits_3_without_registering() {
    let bus = PrivateBus::start("nowayland");
    let dir = TempDir::new("alpheus-polkit-nowayland");
    let authority = FakeAuthority::start(&bus, false);
    let mut agent = start_agent(&bus, &fake_prompt(&dir.0, "exit 0"), false);
    assert_eq!(exit_of(&mut agent, WITHIN).expect("the agent exits").code(), Some(3));
    assert_eq!(authority.registered(Duration::from_millis(100)), None);
}
