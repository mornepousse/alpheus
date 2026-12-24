//! Tests of the agent's dispatch: calls built by hand, effects read back, no bus.

use crate::polkitd::agent::{AGENT_IFACE, Agent, CANCELLED, MAX_QUEUED};
use crate::polkitd::effect::Effect;
use crate::polkitd::register::AGENT_PATH;
use crate::process::prompt::outcome::PromptOutcome;
use alpheus_common::polkit_request::request::{MAX_COOKIE, Request};
use alpheus_common::polkit_request::{identity::Identity, probe::HelperPaths};
use dbus::Message;
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::message::MessageType;
use std::collections::HashMap;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

const OWNER: &str = ":1.7";

fn agent() -> Agent {
    Agent::new(OWNER.into(), Box::new(|| HelperPaths { socket: Some("/sock".into()), setuid: None }))
}

fn ident(kind: &str, key: &str, n: u32) -> (String, PropMap) {
    let mut details = PropMap::new();
    details.insert(key.into(), Variant(Box::new(n) as Box<dyn RefArg>));
    (kind.into(), details)
}

fn begin_args(cookie: &str, message: &str, ids: Vec<(String, PropMap)>) -> Message {
    let mut call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, AGENT_IFACE, "BeginAuthentication").unwrap();
    call.append_all(("org.example.action", message, "icon", HashMap::<String, String>::new(), cookie, ids));
    call
}

fn from(mut call: Message, serial: u32, sender: &str) -> Message {
    call.set_serial(serial);
    call.set_sender(Some(sender.into()));
    call
}

fn begin(serial: u32, cookie: &str) -> Message {
    from(begin_args(cookie, "Run it", vec![ident("unix-user", "uid", 1000), ident("unix-group", "gid", 10)]), serial, OWNER)
}

fn cancel(serial: u32, cookie: &str) -> Message {
    let call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, AGENT_IFACE, "CancelAuthentication").unwrap();
    from(call.append1(cookie), serial, OWNER)
}

fn replies_to(effects: &[Effect], serial: u32) -> Vec<&Message> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Send(m) if m.get_reply_serial() == Some(serial) => Some(m),
            _ => None,
        })
        .collect()
}

fn is_error(m: &Message, name: &str) -> bool {
    m.msg_type() == MessageType::Error && m.duplicate().unwrap().as_result().err().and_then(|e| e.name().map(|n| n == name)) == Some(true)
}

fn started(effects: &[Effect]) -> Option<&Request> {
    effects.iter().find_map(|e| if let Effect::Start(r) = e { Some(r) } else { None })
}

fn stops(effects: &[Effect]) -> usize {
    effects.iter().filter(|e| matches!(e, Effect::Stop)).count()
}

#[test]
fn begin_starts_a_prompt_with_the_request() {
    let mut a = agent();
    let fx = a.on_call(begin(1, "ck1"));
    let r = started(&fx).expect("a prompt starts");
    assert_eq!(r.cookie, "ck1");
    assert_eq!(r.message, "Run it");
    assert_eq!(r.identities, vec![Identity::User(1000), Identity::Group(10)]);
    assert_eq!(r.helper.socket.as_deref(), Some(std::path::Path::new("/sock")));
    assert!(replies_to(&fx, 1).is_empty(), "the reply is held");
    assert!(a.is_running());
}

#[test]
fn unknown_identity_kinds_are_skipped() {
    let mut a = agent();
    let ids = vec![ident("unix-netgroup", "name", 1), ident("unix-user", "uid", 5)];
    let fx = a.on_call(from(begin_args("c", "m", ids), 1, OWNER));
    assert_eq!(started(&fx).unwrap().identities, vec![Identity::User(5)]);
}

#[test]
fn an_authenticated_prompt_replies_empty() {
    let mut a = agent();
    a.on_call(begin(1, "c"));
    let fx = a.on_prompt_exit(PromptOutcome::Authenticated);
    let r = replies_to(&fx, 1);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].msg_type(), MessageType::MethodReturn);
    assert!(!a.is_running());
}

#[test]
fn a_cancelled_or_failed_prompt_replies_cancelled() {
    for outcome in [PromptOutcome::Cancelled, PromptOutcome::Failed] {
        let mut a = agent();
        a.on_call(begin(1, "c"));
        let fx = a.on_prompt_exit(outcome);
        let r = replies_to(&fx, 1);
        assert_eq!(r.len(), 1);
        assert!(is_error(r[0], CANCELLED));
    }
}

#[test]
fn a_second_begin_waits_then_starts() {
    let mut a = agent();
    a.on_call(begin(1, "one"));
    let fx = a.on_call(begin(2, "two"));
    assert!(started(&fx).is_none(), "one prompt at a time");
    assert!(replies_to(&fx, 2).is_empty());
    let fx = a.on_prompt_exit(PromptOutcome::Authenticated);
    assert_eq!(replies_to(&fx, 1).len(), 1);
    assert_eq!(started(&fx).expect("the queued one starts").cookie, "two");
    assert!(a.is_running());
    let fx = a.on_prompt_exit(PromptOutcome::Authenticated);
    assert_eq!(replies_to(&fx, 2).len(), 1);
    assert!(started(&fx).is_none());
    assert!(!a.is_running());
}

#[test]
fn cancel_of_the_running_cookie_stops_and_replies_at_exit() {
    let mut a = agent();
    a.on_call(begin(1, "c"));
    let fx = a.on_call(cancel(2, "c"));
    assert_eq!(stops(&fx), 1);
    assert_eq!(replies_to(&fx, 2)[0].msg_type(), MessageType::MethodReturn);
    assert!(replies_to(&fx, 1).is_empty(), "the held call answers at exit");
    // The prompt may still have authenticated before it died: a stop wins, polkit asked for it.
    let fx = a.on_prompt_exit(PromptOutcome::Authenticated);
    assert!(is_error(replies_to(&fx, 1)[0], CANCELLED));
}

#[test]
fn cancel_of_a_queued_cookie_replies_cancelled_at_once() {
    let mut a = agent();
    a.on_call(begin(1, "one"));
    a.on_call(begin(2, "two"));
    let fx = a.on_call(cancel(3, "two"));
    assert_eq!(stops(&fx), 0);
    assert!(is_error(replies_to(&fx, 2)[0], CANCELLED));
    assert_eq!(replies_to(&fx, 3).len(), 1);
    let fx = a.on_prompt_exit(PromptOutcome::Authenticated);
    assert!(started(&fx).is_none(), "the removed one never starts");
}

#[test]
fn cancel_of_an_unknown_cookie_is_just_returned() {
    let mut a = agent();
    let fx = a.on_call(cancel(5, "nope"));
    assert_eq!(fx.len(), 1);
    assert_eq!(replies_to(&fx, 5)[0].msg_type(), MessageType::MethodReturn);
    a.on_call(begin(1, "c"));
    let fx = a.on_call(cancel(6, "other"));
    assert_eq!((fx.len(), stops(&fx)), (1, 0));
}

#[test]
fn a_foreign_sender_is_denied() {
    let mut a = agent();
    let fx = a.on_call(from(begin_args("c", "m", vec![]), 1, ":1.99"));
    assert!(is_error(replies_to(&fx, 1)[0], "org.freedesktop.DBus.Error.AccessDenied"));
    assert!(!a.is_running());
    let call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, AGENT_IFACE, "CancelAuthentication").unwrap();
    let fx = a.on_call(from(call.append1("c"), 2, ":1.99"));
    assert!(is_error(replies_to(&fx, 2)[0], "org.freedesktop.DBus.Error.AccessDenied"));
}

#[test]
fn bad_arguments_are_invalid_args() {
    let mut a = agent();
    let call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, AGENT_IFACE, "BeginAuthentication").unwrap().append1("only one");
    let fx = a.on_call(from(call, 1, OWNER));
    assert!(is_error(replies_to(&fx, 1)[0], "org.freedesktop.DBus.Error.InvalidArgs"));
    let call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, AGENT_IFACE, "CancelAuthentication").unwrap().append1(7u32);
    let fx = a.on_call(from(call, 2, OWNER));
    assert!(is_error(replies_to(&fx, 2)[0], "org.freedesktop.DBus.Error.InvalidArgs"));
    assert!(!a.is_running());
}

#[test]
fn a_cookie_over_the_cap_is_invalid_args() {
    let mut a = agent();
    let fx = a.on_call(begin(1, &"x".repeat(MAX_COOKIE + 1)));
    assert!(is_error(replies_to(&fx, 1)[0], "org.freedesktop.DBus.Error.InvalidArgs"));
    assert!(!a.is_running());
    let fx = a.on_call(begin(2, &"x".repeat(MAX_COOKIE)));
    assert!(started(&fx).is_some());
}

#[test]
fn introspect_and_unknown_methods() {
    let mut a = agent();
    let call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, "org.freedesktop.DBus.Introspectable", "Introspect").unwrap();
    let fx = a.on_call(from(call, 1, ":1.99"));
    let xml: &str = replies_to(&fx, 1)[0].read1().unwrap();
    assert!(xml.contains("BeginAuthentication") && xml.contains("CancelAuthentication"));
    let call = Message::new_method_call("org.alpheus.Agent", AGENT_PATH, AGENT_IFACE, "Nope").unwrap();
    let fx = a.on_call(from(call, 2, OWNER));
    assert!(is_error(replies_to(&fx, 2)[0], "org.freedesktop.DBus.Error.UnknownMethod"));
}

#[test]
fn shutdown_cancels_every_held_call() {
    let mut a = agent();
    a.on_call(begin(1, "one"));
    a.on_call(begin(2, "two"));
    let fx = a.on_shutdown();
    assert_eq!(stops(&fx), 1);
    assert!(is_error(replies_to(&fx, 1)[0], CANCELLED));
    assert!(is_error(replies_to(&fx, 2)[0], CANCELLED));
    assert!(!a.is_running());
    assert!(a.on_shutdown().is_empty());
}

#[test]
fn every_begin_gets_one_reply() {
    let mut a = agent();
    let mut all: Vec<Effect> = Vec::new();
    all.extend(a.on_call(begin(1, "a")));
    all.extend(a.on_call(begin(2, "b")));
    all.extend(a.on_call(begin(3, "c")));
    all.extend(a.on_call(cancel(10, "b")));
    all.extend(a.on_call(cancel(11, "a")));
    all.extend(a.on_call(cancel(12, "a")));
    all.extend(a.on_prompt_exit(PromptOutcome::Cancelled));
    all.extend(a.on_prompt_exit(PromptOutcome::Failed));
    all.extend(a.on_call(begin(4, "d")));
    all.extend(a.on_shutdown());
    all.extend(a.on_prompt_exit(PromptOutcome::Authenticated));
    for serial in 1..=4 {
        assert_eq!(replies_to(&all, serial).len(), 1, "Begin {serial}");
    }
    for serial in 10..=12 {
        assert_eq!(replies_to(&all, serial).len(), 1, "Cancel {serial}");
    }
}

#[test]
fn outcome_of_exit_statuses() {
    assert_eq!(PromptOutcome::of(ExitStatus::from_raw(0)), PromptOutcome::Authenticated);
    assert_eq!(PromptOutcome::of(ExitStatus::from_raw(1 << 8)), PromptOutcome::Cancelled);
    assert_eq!(PromptOutcome::of(ExitStatus::from_raw(2 << 8)), PromptOutcome::Failed);
    assert_eq!(PromptOutcome::of(ExitStatus::from_raw(15)), PromptOutcome::Failed, "killed by a signal");
}

#[test]
fn a_full_queue_answers_cancelled_at_once() {
    let mut a = agent();
    a.on_call(begin(1, "running"));
    for i in 0..MAX_QUEUED {
        let serial = 100 + i as u32;
        let fx = a.on_call(begin(serial, &format!("q{i}")));
        assert!(fx.is_empty(), "queued, reply held");
    }
    let fx = a.on_call(begin(999, "over"));
    assert_eq!(replies_to(&fx, 999).len(), 1);
    assert!(is_error(replies_to(&fx, 999)[0], CANCELLED));
    // The over-the-cap one is gone for good: draining the rest never starts it.
    let mut all = Vec::new();
    for _ in 0..=MAX_QUEUED {
        all.extend(a.on_prompt_exit(PromptOutcome::Authenticated));
    }
    assert!(!all.iter().any(|e| matches!(e, Effect::Start(r) if r.cookie == "over")));
    assert_eq!(replies_to(&all, 999).len(), 0, "no second reply");
}

#[test]
fn introspect_answers_on_the_agent_path_only() {
    let mut a = agent();
    let call = Message::new_method_call("org.alpheus.Agent", "/other", "org.freedesktop.DBus.Introspectable", "Introspect").unwrap();
    let fx = a.on_call(from(call, 1, ":1.99"));
    assert!(is_error(replies_to(&fx, 1)[0], "org.freedesktop.DBus.Error.UnknownObject"));
}
