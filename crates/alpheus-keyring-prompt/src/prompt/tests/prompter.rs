use alpheus_card::secret::Secret;

use crate::prompt::answer::Answer;
use crate::prompt::caller::Caller;
use crate::prompt::input::In;
use crate::prompt::kind::Kind;
use crate::prompt::out::Out;
use crate::prompt::prompter::Prompter;
use crate::prompt::variant::Variant;
use crate::wire::exchange::Exchange;

fn caller(name: &str) -> Caller {
    Caller { name: format!(":1.{name}"), path: format!("/org/gnome/keyring/Prompt/{name}") }
}

/// One line per output, for readable failures: the outputs carry no `Debug` on purpose.
fn tags(outs: &[Out]) -> Vec<String> {
    outs.iter()
        .map(|out| match out {
            Out::Ready { to, reply, .. } => format!("Ready({reply}) {}", to.name),
            Out::Done(to) => format!("Done {}", to.name),
            Out::Error { to, name } => format!("Error({name}) {}", to.name),
            Out::ShowCard => "ShowCard".to_owned(),
            Out::UpdateCard => "UpdateCard".to_owned(),
            Out::HideCard => "HideCard".to_owned(),
            Out::ArmDeadline => "ArmDeadline".to_owned(),
            Out::DisarmDeadline => "DisarmDeadline".to_owned(),
            Out::Idle => "Idle".to_owned(),
        })
        .collect()
}

fn ready_exchange(outs: &[Out]) -> &str {
    outs.iter()
        .find_map(|out| match out {
            Out::Ready { exchange, .. } => Some(exchange.as_str()),
            _ => None,
        })
        .expect("a Ready")
}

fn ready_props(outs: &[Out]) -> &[(String, Variant)] {
    outs.iter()
        .find_map(|out| match out {
            Out::Ready { props, .. } => Some(props.as_slice()),
            _ => None,
        })
        .expect("a Ready")
}

/// gcr's client: answers the prompter's first `PromptReady` with its own public key.
struct Client {
    exchange: Exchange,
    caller: Caller,
}

impl Client {
    fn begin(p: &mut Prompter, name: &str) -> (Client, Vec<Out>) {
        let client = Client { exchange: Exchange::new(), caller: caller(name) };
        let outs = p.step(In::Begin(client.caller.clone()), None);
        (client, outs)
    }

    fn ready(&mut self, outs: &[Out]) {
        assert!(self.exchange.receive(ready_exchange(outs)));
    }

    fn perform(&self, kind: Kind, changed: &[(&str, &str)]) -> In {
        In::Perform {
            caller: self.caller.clone(),
            kind,
            changed: changed.iter().map(|(k, v)| ((*k).to_owned(), Variant::Str((*v).to_owned()))).collect(),
            exchange: self.exchange.begin(),
        }
    }

    fn open(&self, outs: &[Out]) -> Option<Vec<u8>> {
        let mut out = Secret::new();
        self.exchange.open(ready_exchange(outs), &mut out).then(|| out.bytes().to_vec())
    }
}

#[test]
fn unlock_flow() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    assert_eq!(tags(&outs), ["Ready() :1.A"]);
    a.ready(&outs);

    let outs = p.step(a.perform(Kind::Password, &[("message", "Unlock")]), None);
    assert_eq!(tags(&outs), ["ShowCard", "ArmDeadline"]);
    assert_eq!(p.props().and_then(|props| props.message.as_deref()), Some("Unlock"));
    assert!(p.asking() == Some(Kind::Password));

    let outs = p.step(In::Answered(Answer::Password), Some("pé".as_bytes()));
    assert_eq!(tags(&outs), ["Ready(yes) :1.A", "DisarmDeadline"]);
    assert_eq!(a.open(&outs).as_deref(), Some("pé".as_bytes()));
    assert!(ready_props(&outs).contains(&("password-strength".to_owned(), Variant::Int(1))));
    assert!(ready_props(&outs).contains(&("choice-chosen".to_owned(), Variant::Bool(false))));

    let outs = p.step(In::Stop(a.caller.clone()), None);
    assert_eq!(tags(&outs), ["HideCard", "Done :1.A", "Idle"]);
    assert!(p.props().is_none());
}

#[test]
fn wrong_then_right_keeps_one_card() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    p.step(a.perform(Kind::Password, &[]), None);
    p.step(In::Answered(Answer::Password), Some(b"wrong"));

    let outs = p.step(a.perform(Kind::Password, &[("warning", "The password was incorrect")]), None);
    assert_eq!(tags(&outs), ["UpdateCard", "ArmDeadline"]);
    assert_eq!(p.props().and_then(|props| props.warning.as_deref()), Some("The password was incorrect"));
    let outs = p.step(In::Answered(Answer::Password), Some(b"right"));
    assert_eq!(a.open(&outs).as_deref(), Some(&b"right"[..]));
}

#[test]
fn cancel_replies_no() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    p.step(a.perform(Kind::Password, &[]), None);
    let outs = p.step(In::Answered(Answer::Cancelled), Some(b"typed"));
    assert_eq!(tags(&outs), ["Ready(no) :1.A", "DisarmDeadline"]);
    assert_eq!(a.open(&outs), None, "no secret travels with a refusal");
    assert!(ready_props(&outs).iter().all(|(k, _)| k != "password-strength"));
}

#[test]
fn timeout_replies_no() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    p.step(a.perform(Kind::Password, &[]), None);
    let outs = p.step(In::TimedOut, None);
    assert_eq!(tags(&outs), ["Ready(no) :1.A", "DisarmDeadline"]);
    assert!(p.asking().is_none());
    assert!(tags(&p.step(In::TimedOut, None)).is_empty(), "a late deadline does nothing");
}

#[test]
fn confirm_replies_yes_without_a_secret() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    assert_eq!(tags(&p.step(a.perform(Kind::Confirm, &[]), None)), ["ShowCard", "ArmDeadline"]);
    let outs = p.step(In::Answered(Answer::Confirmed), None);
    assert_eq!(tags(&outs), ["Ready(yes) :1.A", "DisarmDeadline"]);
    assert_eq!(a.open(&outs), None);
    assert!(ready_props(&outs).iter().all(|(k, _)| k != "password-strength"));
}

#[test]
fn second_caller_waits() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    let (_b, outs) = Client::begin(&mut p, "B");
    assert!(outs.is_empty());
    p.step(a.perform(Kind::Password, &[]), None);
    let outs = p.step(In::Stop(a.caller.clone()), None);
    assert_eq!(tags(&outs), ["DisarmDeadline", "HideCard", "Done :1.A", "Ready() :1.B"]);
}

#[test]
fn same_caller_begin_twice_fails() {
    let mut p = Prompter::new();
    let (a, _) = Client::begin(&mut p, "A");
    let outs = p.step(In::Begin(a.caller.clone()), None);
    assert_eq!(tags(&outs), ["Error(org.freedesktop.DBus.Error.Failed) :1.A"]);
    // Queued twice is the same: one place in the queue.
    let (b, _) = Client::begin(&mut p, "B");
    let outs = p.step(In::Begin(b.caller.clone()), None);
    assert_eq!(tags(&outs), ["Error(org.freedesktop.DBus.Error.Failed) :1.B"]);
    p.step(In::Stop(a.caller.clone()), None);
    let outs = p.step(In::Stop(b.caller.clone()), None);
    assert_eq!(tags(&outs), ["Done :1.B", "Idle"]);
}

#[test]
fn perform_from_non_active_fails() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    let (b, _) = Client::begin(&mut p, "B");
    let outs = p.step(b.perform(Kind::Password, &[]), None);
    assert_eq!(tags(&outs), ["Error(org.freedesktop.DBus.Error.Failed) :1.B"]);
    let stranger = Client { exchange: Exchange::new(), caller: caller("C") };
    let outs = p.step(stranger.perform(Kind::Password, &[]), None);
    assert_eq!(tags(&outs), ["Error(org.freedesktop.DBus.Error.Failed) :1.C"]);
    // The active caller performing again while its card asks: never a second card.
    p.step(a.perform(Kind::Password, &[]), None);
    let outs = p.step(a.perform(Kind::Password, &[]), None);
    assert_eq!(tags(&outs), ["Error(org.freedesktop.DBus.Error.Failed) :1.A"]);
}

#[test]
fn a_bad_exchange_is_invalid_args_and_shows_nothing() {
    let mut p = Prompter::new();
    let (a, _) = Client::begin(&mut p, "A");
    let outs = p.step(
        In::Perform {
            caller: a.caller.clone(),
            kind: Kind::Password,
            changed: Vec::new(),
            exchange: "[sx-aes-1]\npublic=AQ==\n".to_owned(),
        },
        None,
    );
    assert_eq!(tags(&outs), ["Error(org.freedesktop.DBus.Error.InvalidArgs) :1.A"]);
    assert!(p.asking().is_none());
}

#[test]
fn active_vanishes_next_shows() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    let (_b, _) = Client::begin(&mut p, "B");
    p.step(a.perform(Kind::Password, &[]), None);
    let outs = p.step(In::Vanished(a.caller.name.clone()), None);
    assert_eq!(tags(&outs), ["DisarmDeadline", "HideCard", "Ready() :1.B"]);
    assert!(outs.iter().all(|out| !tags(std::slice::from_ref(out))[0].ends_with(":1.A")));
}

#[test]
fn queued_vanishes_is_dropped() {
    let mut p = Prompter::new();
    let (a, _) = Client::begin(&mut p, "A");
    let (b, _) = Client::begin(&mut p, "B");
    assert!(p.step(In::Vanished(b.caller.name.clone()), None).is_empty());
    let outs = p.step(In::Stop(a.caller.clone()), None);
    assert_eq!(tags(&outs), ["Done :1.A", "Idle"]);
}

#[test]
fn a_vanished_name_takes_all_its_callbacks() {
    // gcr's on_caller_vanished stops every callback of the name, active and queued.
    let mut p = Prompter::new();
    let (a, _) = Client::begin(&mut p, "A");
    let second = Caller { name: a.caller.name.clone(), path: "/org/gnome/keyring/Prompt/A2".into() };
    assert!(p.step(In::Begin(second), None).is_empty());
    let outs = p.step(In::Vanished(a.caller.name.clone()), None);
    assert_eq!(tags(&outs), ["Idle"]);
}

#[test]
fn stop_of_an_unknown_caller_does_nothing() {
    let mut p = Prompter::new();
    let (_a, _) = Client::begin(&mut p, "A");
    assert!(p.step(In::Stop(caller("Z")), None).is_empty());
}

#[test]
fn an_answer_without_a_card_does_nothing() {
    let mut p = Prompter::new();
    assert!(p.step(In::Answered(Answer::Password), Some(b"pw")).is_empty());
    let (_a, _) = Client::begin(&mut p, "A");
    assert!(p.step(In::Answered(Answer::Cancelled), None).is_empty());
}

#[test]
fn strength_zero_for_empty() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    p.step(a.perform(Kind::Password, &[]), None);
    let outs = p.step(In::Answered(Answer::Password), Some(b""));
    assert_eq!(tags(&outs), ["Ready(yes) :1.A", "DisarmDeadline"]);
    assert!(ready_props(&outs).contains(&("password-strength".to_owned(), Variant::Int(0))));
    assert_eq!(a.open(&outs).as_deref(), Some(&b""[..]));
}

#[test]
fn choice_never_shown_and_false() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    p.step(a.perform(Kind::Password, &[("choice-label", "Automatically unlock")]), None);
    let outs = p.step(In::Answered(Answer::Password), Some(b"pw"));
    assert!(ready_props(&outs).contains(&("choice-chosen".to_owned(), Variant::Bool(false))));
}

#[test]
fn each_caller_gets_its_own_exchange_and_props() {
    let mut p = Prompter::new();
    let (mut a, outs) = Client::begin(&mut p, "A");
    a.ready(&outs);
    let (mut b, _) = Client::begin(&mut p, "B");
    p.step(a.perform(Kind::Password, &[("warning", "Wrong")]), None);
    let outs = p.step(In::Stop(a.caller.clone()), None);
    b.ready(&outs);
    assert!(p.props().is_some_and(|props| props.warning.is_none()));
    p.step(b.perform(Kind::Password, &[]), None);
    let outs = p.step(In::Answered(Answer::Password), Some(b"pw"));
    assert_eq!(b.open(&outs).as_deref(), Some(&b"pw"[..]));
}
