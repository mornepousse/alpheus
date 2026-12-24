use dbus::arg::{PropMap, RefArg, Variant as DVariant};
use dbus::message::MessageType;
use dbus::strings::BusName;
use dbus::strings::ErrorName;

use super::*;
use crate::prompt::caller::Caller;
use crate::prompt::kind::Kind;
use crate::prompt::variant::Variant;

const CLIENT: &str = ":1.7";
const CALLBACK: &str = "/org/gnome/keyring/Prompt/p1";

fn call(path: &str, iface: &str, member: &str) -> Message {
    let mut m = Message::new_method_call(SYSTEM_PROMPTER, path, iface, member).unwrap();
    m.set_sender(Some(BusName::new(CLIENT).unwrap()));
    m.set_serial(3);
    m
}

fn prompter_call(member: &str) -> Message {
    call(PROMPTER_PATH, PROMPTER_IFACE, member)
}

fn path(p: &str) -> dbus::Path<'static> {
    dbus::Path::new(p.to_owned()).unwrap()
}

fn props(pairs: &[(&str, Box<dyn RefArg>)]) -> PropMap {
    pairs.iter().map(|(k, v)| (k.to_string(), DVariant(v.box_clone()))).collect()
}

fn error_name(d: Decoded) -> String {
    match d {
        Decoded::Reply(mut m) => m.as_result().unwrap_err().name().unwrap().to_owned(),
        _ => panic!("not a reply"),
    }
}

fn reply(d: Decoded) -> Message {
    match d {
        Decoded::Reply(m) => m,
        _ => panic!("not a reply"),
    }
}

fn the_caller() -> Caller {
    Caller { name: CLIENT.to_owned(), path: CALLBACK.to_owned() }
}

#[test]
fn begin_and_stop_decode_to_their_caller() {
    let Decoded::In(In::Begin(c)) = decode(&prompter_call("BeginPrompting").append1(path(CALLBACK))) else {
        panic!("a Begin");
    };
    assert!(c == the_caller());
    let Decoded::In(In::Stop(c)) = decode(&prompter_call("StopPrompting").append1(path(CALLBACK))) else {
        panic!("a Stop");
    };
    assert!(c == the_caller());
}

#[test]
fn perform_decodes_its_kind_properties_and_exchange() {
    for (kind, word) in [(Kind::Password, "password"), (Kind::Confirm, "confirm")] {
        let changed = props(&[
            ("title", Box::new("Unlock".to_owned())),
            ("password-new", Box::new(true)),
            ("password-strength", Box::new(3i32)),
            ("caller-window", Box::new(7u64)),
        ]);
        let m = prompter_call("PerformPrompt").append3(path(CALLBACK), word, changed).append1("[sx-aes-1]\n");
        let Decoded::In(In::Perform { caller, kind: k, mut changed, exchange }) = decode(&m) else {
            panic!("a Perform");
        };
        assert!(caller == the_caller());
        assert_eq!(k, kind);
        assert_eq!(exchange, "[sx-aes-1]\n");
        changed.sort_by(|a, b| a.0.cmp(&b.0));
        let keys: Vec<&str> = changed.iter().map(|(k, _)| k.as_str()).collect();
        // A type with no `Variant` (the u64) is left out; the prompter ignores what it does not know.
        assert_eq!(keys, ["password-new", "password-strength", "title"]);
        assert!(changed[0].1 == Variant::Bool(true));
        assert!(changed[1].1 == Variant::Int(3));
        assert!(changed[2].1 == Variant::Str("Unlock".to_owned()));
    }
}

#[test]
fn an_unknown_prompt_type_is_invalid_args() {
    // gcr-system-prompter.c l. 936-942: "Invalid type argument".
    let m = prompter_call("PerformPrompt").append3(path(CALLBACK), "secret", PropMap::new()).append1("");
    assert_eq!(error_name(decode(&m)), INVALID_ARGS);
}

#[test]
fn wrong_arguments_are_invalid_args() {
    for m in [
        prompter_call("BeginPrompting").append1("not a path"),
        prompter_call("StopPrompting"),
        prompter_call("PerformPrompt").append2(path(CALLBACK), "password"),
    ] {
        assert_eq!(error_name(decode(&m)), INVALID_ARGS);
    }
}

#[test]
fn other_methods_and_objects_are_unknown() {
    assert_eq!(error_name(decode(&prompter_call("Bogus"))), "org.freedesktop.DBus.Error.UnknownMethod");
    let elsewhere = call("/elsewhere", PROMPTER_IFACE, "BeginPrompting").append1(path(CALLBACK));
    assert_eq!(error_name(decode(&elsewhere)), "org.freedesktop.DBus.Error.UnknownMethod");
    let introspect = call("/elsewhere", "org.freedesktop.DBus.Introspectable", "Introspect");
    assert_eq!(error_name(decode(&introspect)), "org.freedesktop.DBus.Error.UnknownObject");
}

#[test]
fn introspection_and_peer_are_answered() {
    let xml: String = reply(decode(&call(PROMPTER_PATH, "org.freedesktop.DBus.Introspectable", "Introspect"))).read1().unwrap();
    for needle in ["org.gnome.keyring.internal.Prompter", "BeginPrompting", "PerformPrompt", "StopPrompting", "a{sv}"] {
        assert!(xml.contains(needle), "{needle}");
    }
    let ping = reply(decode(&call(PROMPTER_PATH, "org.freedesktop.DBus.Peer", "Ping")));
    assert_eq!(ping.msg_type(), MessageType::MethodReturn);
}

#[test]
fn signals_and_replies_are_not_calls() {
    let signal = Message::new_signal(PROMPTER_PATH, PROMPTER_IFACE, "Bogus").unwrap();
    assert!(matches!(decode(&signal), Decoded::Ignore));
}

#[test]
fn prompt_ready_is_a_call_without_auto_start() {
    let props = vec![("choice-chosen".to_owned(), Variant::Bool(false)), ("password-strength".to_owned(), Variant::Int(1))];
    let m = ready_call(&the_caller(), "yes", &props, "[sx-aes-1]\n").unwrap();
    assert_eq!(m.msg_type(), MessageType::MethodCall);
    assert!(!m.get_auto_start(), "never starts a client");
    assert!(!m.get_no_reply(), "the client answers, and the answer is read and dropped");
    assert_eq!(m.destination().as_deref(), Some(CLIENT));
    assert_eq!(m.path().as_deref(), Some(CALLBACK));
    assert_eq!(m.interface().as_deref(), Some(CALLBACK_IFACE));
    assert_eq!(m.member().as_deref(), Some("PromptReady"));
    let (reply, map, exchange): (String, PropMap, String) = m.read3().unwrap();
    assert_eq!((reply.as_str(), exchange.as_str()), ("yes", "[sx-aes-1]\n"));
    assert_eq!(map["choice-chosen"].0.as_any().downcast_ref::<bool>(), Some(&false));
    assert_eq!(map["password-strength"].0.as_any().downcast_ref::<i32>(), Some(&1));
}

#[test]
fn prompt_done_is_a_call_without_auto_start() {
    let m = done_call(&the_caller()).unwrap();
    assert!(!m.get_auto_start());
    assert_eq!(m.destination().as_deref(), Some(CLIENT));
    assert_eq!(m.path().as_deref(), Some(CALLBACK));
    assert_eq!(m.interface().as_deref(), Some(CALLBACK_IFACE));
    assert_eq!(m.member().as_deref(), Some("PromptDone"));
    assert!(m.read1::<&str>().is_err(), "no argument");
}

fn owner_changed(sender: &str, name: &str, old: &str, new: &str) -> Message {
    let mut m = Message::new_signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged").unwrap().append3(name, old, new);
    m.set_sender(Some(BusName::new(sender).unwrap()));
    m
}

#[test]
fn a_name_without_owner_has_vanished() {
    assert_eq!(vanished(&owner_changed("org.freedesktop.DBus", CLIENT, CLIENT, "")).as_deref(), Some(CLIENT));
    assert_eq!(vanished(&owner_changed("org.freedesktop.DBus", CLIENT, "", CLIENT)), None, "appearing");
    // A peer can unicast a forged signal: only the bus daemon's counts.
    assert_eq!(vanished(&owner_changed(":1.9", CLIENT, CLIENT, "")), None);
}

#[test]
fn the_owner_watch_is_on_the_one_name() {
    assert_eq!(
        owner_rule(CLIENT),
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0=':1.7'"
    );
}

/// An Error answering the owner check of serial 9, from `sender`.
fn check_error(sender: &str) -> Message {
    let mut ask = bus_call("GetNameOwner");
    ask.set_serial(9);
    let name = ErrorName::new("org.freedesktop.DBus.Error.NameHasNoOwner").unwrap();
    let mut m = ask.error(&name, c"no owner");
    m.set_sender(Some(BusName::new(sender).unwrap()));
    m
}

#[test]
fn an_owner_check_error_from_a_peer_is_ignored() {
    let mut checks = HashMap::from([(9, CLIENT.to_owned())]);
    assert_eq!(failed_check(&mut checks, &check_error(":1.99")), None);
    assert!(checks.contains_key(&9), "the check stays pending for the real answer");
}

#[test]
fn an_owner_check_error_from_the_bus_daemon_names_the_gone_caller() {
    let mut checks = HashMap::from([(9, CLIENT.to_owned())]);
    assert_eq!(failed_check(&mut checks, &check_error(DBUS)).as_deref(), Some(CLIENT));
    assert!(checks.is_empty());
}
