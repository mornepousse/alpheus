use crate::follow::mpris;
use crate::wire::names::*;

/// The three MPRIS rules: signals only, from the namespace, the Player interface, the MPRIS object.
#[test]
fn the_mpris_rules_are_narrow() {
    assert_eq!(
        MPRIS_OWNER_RULE,
        format!(
            "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='{MPRIS_INTERFACE}'"
        )
    );
    assert_eq!(
        MPRIS_PROPERTIES_RULE,
        format!(
            "type='signal',interface='{PROPERTIES_INTERFACE}',member='PropertiesChanged',path='{MPRIS_PATH}',arg0='{MPRIS_PLAYER_INTERFACE}'"
        )
    );
    assert_eq!(MPRIS_SEEKED_RULE, format!("type='signal',interface='{MPRIS_PLAYER_INTERFACE}',member='Seeked',path='{MPRIS_PATH}'"));
    assert_eq!(format!("{MPRIS_INTERFACE}."), mpris::players::MPRIS_PREFIX, "the namespace is the prefix without its dot");
}

/// The server's identity: one name, object and interface; what it
/// advertises; what it says it is.
#[test]
fn the_notification_server_names_and_capabilities() {
    assert_eq!(NOTIFICATIONS_NAME, "org.freedesktop.Notifications");
    assert_eq!(NOTIFICATIONS_PATH, "/org/freedesktop/Notifications");
    assert_eq!(NOTIFICATIONS_INTERFACE, NOTIFICATIONS_NAME);
    assert_eq!(CAPABILITIES, ["actions", "body", "persistence", "x-canonical-private-synchronous"]);
    for never in ["body-markup", "body-hyperlinks", "body-images", "icon-static", "sound", "inline-reply"] {
        assert!(!CAPABILITIES.contains(&never), "{never} is not advertised");
    }
    assert_eq!((SERVER_NAME, SERVER_VENDOR, SPEC_VERSION), ("alpheus", "alpheus", "1.3"));
}
