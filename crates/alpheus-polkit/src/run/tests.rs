//! Tests of the resident's choices that need no bus: where the prompt is.

use super::*;

#[test]
fn the_prompt_argument_wins() {
    let exists = |p: &Path| p == Path::new("/opt/p") || p == Path::new("/usr/bin/alpheus-polkit-prompt");
    let got = prompt_path(Some("/opt/p".into()), Ok("/usr/bin/alpheus-polkit".into()), exists);
    assert_eq!(got, Some(PathBuf::from("/opt/p")));
    // An argument naming nothing is not replaced behind the owner's back.
    assert_eq!(prompt_path(Some("/gone".into()), Ok("/usr/bin/alpheus-polkit".into()), exists), None);
}

#[test]
fn the_sibling_is_found_beside_the_executable() {
    let exists = |p: &Path| p == Path::new("/usr/bin/alpheus-polkit-prompt");
    let got = prompt_path(None, Ok("/usr/bin/alpheus-polkit".into()), exists);
    assert_eq!(got, Some(PathBuf::from("/usr/bin/alpheus-polkit-prompt")));
}

#[test]
fn no_prompt_anywhere_is_none() {
    assert_eq!(prompt_path(None, Ok("/usr/bin/alpheus-polkit".into()), |_| false), None);
    assert_eq!(prompt_path(None, Err(io::Error::other("no exe")), |_| true), None);
}

fn owner_change(sender: &str, iface: &str) -> Message {
    owner_change_from(sender, iface, ":1.1")
}

fn owner_change_from(sender: &str, iface: &str, old: &str) -> Message {
    let mut m = Message::new_signal("/org/freedesktop/DBus", iface, "NameOwnerChanged").unwrap().append3(POLKIT_NAME, old, ":1.2");
    m.set_sender(Some(sender.into()));
    m
}

#[test]
fn only_the_bus_daemon_can_announce_an_owner_change() {
    assert!(is_owner_change(&owner_change("org.freedesktop.DBus", "org.freedesktop.DBus")));
    assert!(!is_owner_change(&owner_change(":1.66", "org.freedesktop.DBus")), "a peer's forged signal");
    assert!(!is_owner_change(&owner_change("org.freedesktop.DBus", "org.example.Other")));
}

#[test]
fn polkit_appearing_is_not_a_restart() {
    // Bus activation: the name goes from nobody to polkitd after the match is in place.
    assert!(!is_owner_change(&owner_change_from("org.freedesktop.DBus", "org.freedesktop.DBus", "")));
}

#[test]
fn another_name_changing_is_not_ours() {
    let mut m = Message::new_signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged").unwrap().append3(
        "org.example",
        ":1.1",
        "",
    );
    m.set_sender(Some("org.freedesktop.DBus".into()));
    assert!(!is_owner_change(&m));
}

#[test]
fn arguments_are_the_prompt_path_or_an_error() {
    use std::os::unix::ffi::OsStringExt;
    let args = |v: Vec<OsString>| parse_args(v.into_iter());
    assert_eq!(args(vec![]), Ok(None));
    assert_eq!(args(vec!["--prompt".into(), "/p".into()]), Ok(Some(PathBuf::from("/p"))));
    assert_eq!(args(vec!["--prompt".into()]), Err(()));
    assert_eq!(args(vec![OsString::from_vec(vec![0xff, 0xfe])]), Err(()), "a non-UTF-8 argument is refused, not a panic");
}
