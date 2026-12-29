use crate::prompt::props::{Props, reply_props};
use crate::prompt::variant::Variant;

fn s(text: &str) -> Variant {
    Variant::Str(text.to_owned())
}

fn changed(pairs: &[(&str, Variant)]) -> Vec<(String, Variant)> {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect()
}

#[test]
fn merge_takes_the_known_keys() {
    let mut props = Props::default();
    props.merge(&changed(&[
        ("title", s("Unlock Keyring")),
        ("message", s("Authentication required")),
        ("description", s("An application wants access")),
        ("warning", s("The password was incorrect")),
        ("password-new", Variant::Bool(true)),
        ("continue-label", s("Unlock")),
        ("cancel-label", s("Cancel")),
    ]));
    assert_eq!(props.title.as_deref(), Some("Unlock Keyring"));
    assert_eq!(props.message.as_deref(), Some("Authentication required"));
    assert_eq!(props.description.as_deref(), Some("An application wants access"));
    assert_eq!(props.warning.as_deref(), Some("The password was incorrect"));
    assert!(props.password_new);
    assert_eq!(props.continue_label.as_deref(), Some("Unlock"));
    assert_eq!(props.cancel_label.as_deref(), Some("Cancel"));
}

#[test]
fn merge_keeps_what_is_not_changed_and_clears_empty_text() {
    let mut props = Props::default();
    props.merge(&changed(&[("message", s("Unlock")), ("warning", s("Wrong"))]));
    props.merge(&changed(&[("warning", s(""))]));
    assert_eq!(props.message.as_deref(), Some("Unlock"));
    assert_eq!(props.warning, None);
}

#[test]
fn unknown_keys_and_wrong_types_are_ignored() {
    let mut props = Props::default();
    props.merge(&changed(&[
        ("caller-window", s("x11:1234")),
        ("choice-label", s("Automatically unlock")),
        ("choice-chosen", Variant::Bool(true)),
        ("password-strength", Variant::Int(3)),
        ("title", Variant::Int(1)),
        ("password-new", s("true")),
        ("something-else", s("x")),
    ]));
    assert!(props.title.is_none() && !props.password_new);
}

#[test]
fn choice_never_shown_and_false() {
    // Props has no field for gcr's choice: the card cannot show it. The reply always says false.
    let mut props = Props::default();
    props.merge(&changed(&[("choice-label", s("Automatically unlock"))]));
    for strength in [None, Some(0), Some(1)] {
        let reply = reply_props(strength);
        assert!(reply.contains(&("choice-chosen".to_owned(), Variant::Bool(false))));
    }
}

#[test]
fn strength_only_when_a_password_was_asked() {
    assert!(reply_props(None).iter().all(|(k, _)| k != "password-strength"));
    assert!(reply_props(Some(0)).contains(&("password-strength".to_owned(), Variant::Int(0))));
    assert!(reply_props(Some(1)).contains(&("password-strength".to_owned(), Variant::Int(1))));
}
