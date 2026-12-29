//! Tests of the registration: session lookup order, the calls' content, failure classes.

use crate::polkitd::register::*;
use dbus::Message;
use dbus::arg::PropMap;

fn never<T>() -> Option<T> {
    panic!("must not be asked")
}

#[test]
fn the_environment_wins_and_logind_is_not_asked() {
    assert_eq!(session_id(Some("c2".into()), never, never), Some("c2".into()));
}

#[test]
fn an_empty_env_falls_to_the_pid_then_the_display() {
    assert_eq!(session_id(Some(String::new()), || Some("7".into()), never), Some("7".into()));
    assert_eq!(session_id(None, || Some(String::new()), || Some("3".into())), Some("3".into()));
}

#[test]
fn none_when_all_fail() {
    assert_eq!(session_id(None, || None, || None), None);
    assert_eq!(session_id(Some(String::new()), || None, || Some(String::new())), None);
}

#[test]
fn locale_order_and_default() {
    let env =
        |set: &'static [(&'static str, &'static str)]| move |k: &str| set.iter().find(|(n, _)| *n == k).map(|(_, v)| (*v).to_string());
    assert_eq!(locale(env(&[("LANG", "fr_FR.UTF-8"), ("LC_ALL", "de_DE")])), "de_DE");
    assert_eq!(locale(env(&[("LANG", "fr_FR.UTF-8"), ("LC_MESSAGES", "it_IT")])), "it_IT");
    assert_eq!(locale(env(&[("LC_ALL", ""), ("LANG", "fr_FR.UTF-8")])), "fr_FR.UTF-8");
    assert_eq!(locale(env(&[])), "C");
}

/// The body's signature: every argument's, one after the other.
fn signature_of(msg: &Message) -> String {
    let mut iter = msg.iter_init();
    let mut out = String::new();
    loop {
        out.push_str(&iter.signature());
        if !iter.next() {
            return out;
        }
    }
}

/// polkit's API takes the object path as a string (`s`), not a D-Bus path (`o`): polkitd answers a
/// call of the wrong signature with InvalidArgs (data/org.freedesktop.PolicyKit1.Authority.xml).
#[test]
fn the_calls_have_polkits_signatures() {
    assert_eq!(signature_of(&register_call("c2", "C")), "(sa{sv})ss");
    assert_eq!(signature_of(&unregister_call("c2")), "(sa{sv})s");
}

#[test]
fn register_call_carries_the_subject_and_path() {
    let msg = register_call("c2", "fr_FR");
    assert_eq!(&*msg.member().unwrap(), "RegisterAuthenticationAgent");
    assert_eq!(&*msg.interface().unwrap(), AUTHORITY_IFACE);
    assert_eq!(&*msg.path().unwrap(), AUTHORITY_PATH);
    assert_eq!(&*msg.destination().unwrap(), POLKIT_NAME);
    let ((kind, details), loc, path) = msg.read3::<(&str, PropMap), &str, &str>().unwrap();
    assert_eq!(kind, "unix-session");
    assert_eq!(details["session-id"].0.as_str(), Some("c2"));
    assert_eq!(loc, "fr_FR");
    assert_eq!(path, AGENT_PATH);
}

#[test]
fn unregister_call_names_the_same_path() {
    let msg = unregister_call("c2");
    assert_eq!(&*msg.member().unwrap(), "UnregisterAuthenticationAgent");
    let ((kind, details), path) = msg.read2::<(&str, PropMap), &str>().unwrap();
    assert_eq!(kind, "unix-session");
    assert_eq!(details["session-id"].0.as_str(), Some("c2"));
    assert_eq!(path, AGENT_PATH);
}

#[test]
fn policykit_errors_are_refusals_others_not_ready() {
    assert_eq!(classify(Some("org.freedesktop.PolicyKit1.Error.Failed")), StartFailure::Refused);
    assert_eq!(classify(Some("org.freedesktop.DBus.Error.ServiceUnknown")), StartFailure::NotReady);
    assert_eq!(classify(Some("org.freedesktop.DBus.Error.NoReply")), StartFailure::NotReady);
    assert_eq!(classify(None), StartFailure::NotReady);
}
